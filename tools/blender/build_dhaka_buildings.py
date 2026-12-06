"""
Spielcade Engine v3.0 — Dhaka Horizon Blender 5.3 Modular Buildings Kit + PBR Atlas
(`tools/blender/build_dhaka_buildings.py`)

Generates:
  1. 1024×1024 16-tile Architectural PBR Texture Atlas (`assets-raw/dhaka-horizon/textures/`):
     - `dhaka_buildings_albedo.png`   (weathered Dhaka terracotta brick, stucco, corrugated shutters,
                                       striped awnings, ribbed blue water tanks, police trim, signage)
     - `dhaka_buildings_orm.png`      (R=AO, G=Roughness, B=Metallic per architectural surface)
     - `dhaka_buildings_emissive.png` (warm interior windows, backlit mall/shop signboards, police beacons)
  2. Triangulated, MikkTSpace-ready, atlas-UV-mapped modular glTF 2.0 pack:
     `assets-raw/dhaka-horizon/models/dhaka_buildings.glb` + `.blend` workspace:
     - `Dhaka_Apartment`   (6-story Dhanmondi/Uttara flat: recessed grilled verandas, chhajja hoods,
                            AC condensers, chhader-ghor & twin sky-blue rooftop water tanks)
     - `Shopping_Mall`     (5-story Gulshan/Bashundhara mall: sculpted chamfered fins, grand portico,
                            recessed illuminated retail atrium & rooftop signboard gantry)
     - `Mall_Atrium_Glass` (separate translucent Fresnel curtain-glass shell for Renderer v3.0)
     - `Corner_Shop_Large` (2-story Dhaka Bazaar block: rolling steel shutters, strut-supported
                            striped rain awning, lit shop counter & backlit fascia signboard)
     - `Corner_Shop_Small` (vibrant single-story pharmacy/grocery corner stall with canopy & counter)
     - `Dhaka_Police_Thana`(Dhaka Metropolitan Police station: 4-column portico, navy/crimson Civic
                            bands, guard watch booth, rooftop flagpole & twin red/blue beacons)
     + `_COL` collision envelopes for all 5 buildings!

Usage:
  & "C:\\Program Files\\Blender Foundation\\Blender 5.3\\blender.exe" --background --python tools/blender/build_dhaka_buildings.py -- --preview-dir "C:\\path\\to\\previews"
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

# 4x4 Tile Atlas Coordinate Map (tx, ty) where ty=0 is bottom row (glTF/Blender V-up)
TILE_BRICK = (0, 0)
TILE_PLASTER_CREAM = (1, 0)
TILE_PLASTER_OCHRE = (2, 0)
TILE_PLASTER_MINT = (3, 0)

TILE_CONCRETE_LIGHT = (0, 1)
TILE_CONCRETE_DARK = (1, 1)
TILE_ALUMINUM = (2, 1)
TILE_STEEL_DARK = (3, 1)

TILE_GLASS_DARK = (0, 2)
TILE_WINDOW_WARM = (1, 2)
TILE_SHUTTER_GREEN = (2, 2)
TILE_AWNING_STRIPE = (3, 2)

TILE_WATER_TANK_BLUE = (0, 3)
TILE_POLICE_NAVY = (1, 3)
TILE_SIGN_TEAL_GOLD = (2, 3)
TILE_POLICE_RED = (3, 3)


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


def generate_dhaka_building_pbr_atlas():
    """Synthesizes 1024x1024 Albedo, ORM (AO/Rough/Metal), and Emissive PNGs for all 16 Dhaka tiles."""
    size = 1024
    tile_px = 256
    albedo_px = [0.0] * (size * size * 4)
    orm_px = [0.0] * (size * size * 4)
    emissive_px = [0.0] * (size * size * 4)

    for ty in range(4):
        for tx in range(4):
            key = (tx, ty)
            x0 = tx * tile_px
            y0 = ty * tile_px
            for ly in range(tile_px):
                v = ly / float(tile_px)
                py = y0 + ly
                row_off = py * size
                for lx in range(tile_px):
                    u = lx / float(tile_px)
                    px = x0 + lx
                    idx = (row_off + px) * 4

                    n1 = hash2(lx // 2 + tx * 97, ly // 2 + ty * 131)
                    n2 = hash2(lx // 6 + tx * 53, ly // 6 + ty * 71)
                    grit = (n1 - 0.5) * 0.08 + (n2 - 0.5) * 0.06
                    # Subtle tropical Dhaka monsoon rain-streak weathering near top/bottom edges
                    rain_stain = 1.0 - 0.14 * math.exp(-((1.0 - v) * 6.5)) * (0.5 + 0.5 * math.sin(u * 38.0 + n2 * 4.0))

                    r, g, b = 0.7, 0.7, 0.7
                    ao, rough, metal = 0.92, 0.75, 0.02
                    er, eg, eb = 0.0, 0.0, 0.0

                    if key == TILE_BRICK:
                        # Iconic weathered Dhaka red-terracotta brick courses with pale cement mortar!
                        rows = 12.0
                        cols = 6.0
                        row_i = int(v * rows)
                        shift = 0.5 if (row_i % 2 == 1) else 0.0
                        bu = (u * cols + shift) % 1.0
                        bv = (v * rows) % 1.0
                        mortar = (bv < 0.11 or bu < 0.065)
                        if mortar:
                            r, g, b = 0.62 + grit, 0.59 + grit, 0.54 + grit
                            ao, rough = 0.76, 0.92
                        else:
                            bv_id = hash2(int(u * cols + shift), row_i)
                            r = (0.56 + 0.14 * bv_id + grit) * rain_stain
                            g = (0.23 + 0.07 * bv_id + grit * 0.6) * rain_stain
                            b = (0.15 + 0.05 * bv_id + grit * 0.5) * rain_stain
                            ao, rough = 0.92, 0.84
                    elif key == TILE_PLASTER_CREAM:
                        panel_seam = (abs(((v * 3.0) % 1.0) - 0.5) > 0.485)
                        s_mul = 0.84 if panel_seam else 1.0
                        r = (0.86 + grit * 0.7) * rain_stain * s_mul
                        g = (0.82 + grit * 0.7) * rain_stain * s_mul
                        b = (0.74 + grit * 0.7) * rain_stain * s_mul
                        ao, rough = (0.80 if panel_seam else 0.94), 0.78
                    elif key == TILE_PLASTER_OCHRE:
                        r = (0.80 + grit * 0.8) * rain_stain
                        g = (0.56 + grit * 0.7) * rain_stain
                        b = (0.28 + grit * 0.5) * rain_stain
                        ao, rough = 0.90, 0.80
                    elif key == TILE_PLASTER_MINT:
                        r = (0.44 + grit * 0.7) * rain_stain
                        g = (0.68 + grit * 0.7) * rain_stain
                        b = (0.58 + grit * 0.7) * rain_stain
                        ao, rough = 0.91, 0.76
                    elif key == TILE_CONCRETE_LIGHT:
                        seam = (abs(((u * 2.0) % 1.0) - 0.5) > 0.485) or (abs(((v * 2.0) % 1.0) - 0.5) > 0.485)
                        m = 0.82 if seam else 1.0
                        r = (0.64 + grit) * m * rain_stain
                        g = (0.63 + grit) * m * rain_stain
                        b = (0.60 + grit) * m * rain_stain
                        ao, rough = (0.78 if seam else 0.92), 0.78
                    elif key == TILE_CONCRETE_DARK:
                        r = 0.25 + grit * 0.7
                        g = 0.26 + grit * 0.7
                        b = 0.28 + grit * 0.7
                        ao, rough = 0.88, 0.82
                    elif key == TILE_ALUMINUM:
                        brush = math.sin(u * 140.0) * 0.025 + grit * 0.4
                        seam = (abs(((v * 4.0) % 1.0) - 0.5) > 0.485)
                        m = 0.75 if seam else 1.0
                        r = (0.76 + brush) * m
                        g = (0.72 + brush) * m
                        b = (0.64 + brush) * m
                        ao, rough, metal = 0.95, 0.28, 0.84
                    elif key == TILE_STEEL_DARK:
                        r, g, b = 0.14 + grit * 0.4, 0.15 + grit * 0.4, 0.18 + grit * 0.4
                        ao, rough, metal = 0.90, 0.42, 0.76
                    elif key == TILE_GLASS_DARK:
                        # Architectural tinted curtain glazing with subtle horizontal Venetian blinds & mullion border
                        frame = (u < 0.04 or u > 0.96 or v < 0.04 or v > 0.96)
                        if frame:
                            r, g, b = 0.16, 0.18, 0.22
                            rough, metal = 0.35, 0.75
                        else:
                            blind = 0.82 + 0.18 * math.sin(v * 90.0)
                            grad = 0.75 + 0.35 * v
                            r, g, b = 0.05 * grad * blind, 0.11 * grad * blind, 0.17 * grad * blind
                            rough, metal = 0.08, 0.72
                    elif key == TILE_WINDOW_WARM:
                        # Warm glowing Dhaka shop & apartment interior with vertical shelf/curtain hints
                        frame = (u < 0.04 or u > 0.96 or v < 0.04 or v > 0.96)
                        if frame:
                            r, g, b = 0.20, 0.18, 0.16
                            rough, metal = 0.48, 0.35
                        else:
                            shelf = 0.78 + 0.22 * math.sin(v * 24.0) * math.cos(u * 14.0)
                            r, g, b = 0.96 * shelf, 0.76 * shelf, 0.46 * shelf
                            er, eg, eb = 0.92 * shelf, 0.66 * shelf, 0.30 * shelf
                            rough, metal = 0.22, 0.12
                    elif key == TILE_SHUTTER_GREEN:
                        # Corrugated Dhaka steel rolling shop shutter slats!
                        slat = 0.76 + 0.24 * math.sin(v * 82.0)
                        lock_bar = (abs(v - 0.18) < 0.035)
                        if lock_bar:
                            r, g, b = 0.18, 0.20, 0.22
                            rough, metal = 0.40, 0.80
                        else:
                            r = (0.10 + grit * 0.4) * slat
                            g = (0.36 + grit * 0.5) * slat
                            b = (0.28 + grit * 0.4) * slat
                            ao, rough, metal = 0.88 * slat, 0.46, 0.60
                    elif key == TILE_AWNING_STRIPE:
                        # Festive bold Dhaka Bazaar red & cream striped corrugated rain canopy!
                        stripe = int(u * 10.0) % 2 == 0
                        corrug = 0.88 + 0.12 * math.sin(u * 120.0)
                        if stripe:
                            r, g, b = 0.72 * corrug, 0.12 * corrug, 0.10 * corrug
                        else:
                            r, g, b = 0.88 * corrug, 0.83 * corrug, 0.72 * corrug
                        ao, rough, metal = 0.92, 0.58, 0.18
                    elif key == TILE_WATER_TANK_BLUE:
                        # Iconic Gazi-style sky-blue ribbed plastic Dhaka rooftop water tank!
                        rib = 0.84 + 0.16 * math.sin(v * 44.0)
                        r, g, b = 0.04 * rib, 0.38 * rib, 0.84 * rib
                        ao, rough, metal = 0.94, 0.30, 0.05
                    elif key == TILE_POLICE_NAVY:
                        # Dhaka Metropolitan Police civic navy + thin gold pin-stripe near bottom
                        gold = abs(v - 0.12) < 0.04
                        if gold:
                            r, g, b = 0.86, 0.68, 0.20
                            rough, metal = 0.32, 0.70
                        else:
                            r, g, b = 0.06 + grit * 0.3, 0.14 + grit * 0.3, 0.36 + grit * 0.4
                            rough, metal = 0.48, 0.10
                    elif key == TILE_SIGN_TEAL_GOLD:
                        # Backlit Dhaka Mall / Shop signboard with dark frame border & graphic banner bands!
                        border = (u < 0.04 or u > 0.96 or v < 0.08 or v > 0.92)
                        if border:
                            r, g, b = 0.10, 0.12, 0.16
                            rough, metal = 0.40, 0.70
                        else:
                            glyph = (0.34 < v < 0.68) and ((int(u * 26.0) % 3) != 0) and (0.10 < u < 0.90)
                            if glyph:
                                r, g, b = 0.98, 0.86, 0.36
                                er, eg, eb = 0.95, 0.80, 0.28
                            else:
                                r, g, b = 0.08, 0.54, 0.64
                                er, eg, eb = 0.10, 0.58, 0.68
                            rough, metal = 0.22, 0.05
                    elif key == TILE_POLICE_RED:
                        # Crisp DMP Police crimson stripe + rooftop red beacon glow
                        r, g, b = 0.78 + grit * 0.3, 0.09, 0.10
                        er, eg, eb = 0.42, 0.05, 0.06
                        rough, metal = 0.36, 0.12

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

    img_albedo = save_img("dhaka_buildings_albedo", albedo_px, is_data=False)
    img_orm = save_img("dhaka_buildings_orm", orm_px, is_data=True)
    img_emissive = save_img("dhaka_buildings_emissive", emissive_px, is_data=False)
    return img_albedo, img_orm, img_emissive


def make_atlas_material(img_albedo, img_orm, img_emissive):
    mat = bpy.data.materials.new(name="Dhaka_Buildings_Atlas_PBR")
    nt = mat.node_tree
    bsdf = nt.nodes.get("Principled BSDF")

    tex_a = nt.nodes.new("ShaderNodeTexImage")
    tex_a.image = img_albedo
    nt.links.new(tex_a.outputs["Color"], bsdf.inputs["Base Color"])

    tex_orm = nt.nodes.new("ShaderNodeTexImage")
    tex_orm.image = img_orm
    sep = nt.nodes.new("ShaderNodeSeparateColor")
    nt.links.new(tex_orm.outputs["Color"], sep.inputs["Color"])
    nt.links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    nt.links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])

    tex_e = nt.nodes.new("ShaderNodeTexImage")
    tex_e.image = img_emissive
    if "Emission Color" in bsdf.inputs:
        nt.links.new(tex_e.outputs["Color"], bsdf.inputs["Emission Color"])
        bsdf.inputs["Emission Strength"].default_value = 1.6

    return mat


def make_simple_mat(name, base_color, metallic=0.0, roughness=0.4, coat=0.0, alpha=1.0):
    mat = bpy.data.materials.new(name=name)
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    if bsdf:
        bsdf.inputs["Base Color"].default_value = (*base_color, 1.0)
        bsdf.inputs["Metallic"].default_value = metallic
        bsdf.inputs["Roughness"].default_value = roughness
        if "Alpha" in bsdf.inputs:
            bsdf.inputs["Alpha"].default_value = alpha
        if coat > 0.0 and "Coat Weight" in bsdf.inputs:
            bsdf.inputs["Coat Weight"].default_value = coat
            bsdf.inputs["Coat Roughness"].default_value = 0.04
    return mat


def assign_tile_box_uvs(bm, tile_xy):
    """Maps every face of `bm` cleanly into atlas tile `tile_xy` with 4px mipmap bleed inset."""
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
        min_u = min(c[0] for c in coords)
        max_u = max(c[0] for c in coords)
        min_v = min(c[1] for c in coords)
        max_v = max(c[1] for c in coords)
        du = max(max_u - min_u, 1e-4)
        dv = max(max_v - min_v, 1e-4)
        for loop, (cu, cv) in zip(face.loops, coords):
            nu = (cu - min_u) / du
            nv = (cv - min_v) / dv
            loop[uv_layer].uv = (u0 + nu * span, v0 + nv * span)


def link_mesh_obj(name, bm, mat=None):
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    if mat is not None:
        obj.data.materials.append(mat)
    return obj


def add_box(parts, size_sp, center_sp, tile, mat, rot_deg_xyz=(0, 0, 0)):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    sx, sy, sz = sp_size(*size_sp)
    for v in bm.verts:
        v.co.x *= sx
        v.co.y *= sy
        v.co.z *= sz
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    assign_tile_box_uvs(bm, tile)
    if any(rot_deg_xyz):
        rx, ry, rz = (math.radians(a) for a in rot_deg_xyz)
        mat_r = Euler((rx, -rz, ry), "XYZ").to_matrix().to_4x4()
        bmesh.ops.transform(bm, matrix=mat_r, verts=bm.verts)
    bmesh.ops.translate(bm, vec=sp(*center_sp), verts=bm.verts)
    parts.append(link_mesh_obj("_part", bm, mat))


def add_cyl_y(parts, radius, height, center_sp, tile, mat, segs=16):
    bm = bmesh.new()
    bmesh.ops.create_cone(
        bm,
        cap_ends=True,
        cap_tris=False,
        segments=segs,
        radius1=radius,
        radius2=radius,
        depth=height,
    )
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    assign_tile_box_uvs(bm, tile)
    bmesh.ops.translate(bm, vec=sp(*center_sp), verts=bm.verts)
    parts.append(link_mesh_obj("_cyl", bm, mat))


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


def build_collider_box(name, size_sp, center_sp, mat_col):
    parts = []
    add_box(parts, size_sp, center_sp, TILE_CONCRETE_DARK, mat_col)
    return join_and_finalize(parts, name, smooth=False)


# ============================================================================
# 1. DHAKA APARTMENT (6-Story Dhanmondi/Uttara Terracotta Brick Flat)
# ============================================================================
def build_dhaka_apartment(mat_atlas, mat_col):
    parts = []
    w, d = 17.6, 17.6
    # Ground-floor stilt colonnade + dark lobby entrance + canopy
    add_box(parts, (w, 0.55, d), (0.0, 0.275, 0.0), TILE_CONCRETE_DARK, mat_atlas)
    add_box(parts, (w - 1.4, 3.1, d - 1.6), (0.0, 2.05, -0.2), TILE_PLASTER_CREAM, mat_atlas)
    for sx in (-7.8, -3.6, 3.6, 7.8):
        add_box(parts, (0.78, 3.2, 0.78), (sx, 2.1, d * 0.5 - 0.5), TILE_CONCRETE_LIGHT, mat_atlas)
    add_box(parts, (8.4, 0.34, 2.4), (0.0, 3.56, d * 0.5 + 0.75), TILE_CONCRETE_LIGHT, mat_atlas)
    add_box(parts, (5.2, 2.55, 0.25), (0.0, 1.82, d * 0.5 - 0.85), TILE_GLASS_DARK, mat_atlas)

    floor_h = 3.2
    for fl in range(5):
        y0 = 3.6 + fl * floor_h
        ym = y0 + floor_h * 0.5
        add_box(parts, (w - 0.4, floor_h - 0.22, d - 0.4), (0.0, ym, 0.0), TILE_BRICK, mat_atlas)
        add_box(parts, (w + 0.30, 0.28, d + 0.30), (0.0, y0 + 0.14, 0.0), TILE_CONCRETE_LIGHT, mat_atlas)

        for face_s in (1.0, -1.0):
            fz = face_s * (d * 0.5 + 0.52)
            for bx in (-4.8, 4.8):
                add_box(parts, (5.3, 0.24, 1.42), (bx, y0 + 0.18, fz), TILE_CONCRETE_LIGHT, mat_atlas)
                add_box(parts, (5.3, 0.62, 0.18), (bx, y0 + 0.60, fz + face_s * 0.60), TILE_PLASTER_CREAM, mat_atlas)
                # Steel Dhaka balcony security grill bars
                for gy in (1.02, 1.44, 1.90, 2.38, 2.84):
                    add_box(parts, (5.2, 0.06, 0.06), (bx, y0 + gy, fz + face_s * 0.60), TILE_STEEL_DARK, mat_atlas)
                for gx in (-2.45, -1.22, 0.0, 1.22, 2.45):
                    add_box(parts, (0.06, 2.15, 0.06), (bx + gx, y0 + 1.92, fz + face_s * 0.60), TILE_STEEL_DARK, mat_atlas)
                win_tile = TILE_WINDOW_WARM if (fl + int(bx > 0)) % 2 == 0 else TILE_GLASS_DARK
                add_box(parts, (4.3, 2.28, 0.16), (bx, y0 + 1.66, face_s * (d * 0.5 - 0.14)), win_tile, mat_atlas)

            add_box(parts, (2.2, 2.38, 0.18), (0.0, y0 + 1.66, face_s * (d * 0.5 - 0.10)), TILE_GLASS_DARK, mat_atlas)
            add_box(parts, (2.8, 0.18, 0.68), (0.0, y0 + 2.86, face_s * (d * 0.5 + 0.24)), TILE_CONCRETE_LIGHT, mat_atlas)

            # Exterior Split-AC condenser boxes + brackets
            if fl in (0, 2, 3, 4):
                ac_x = -1.75 if fl % 2 == 0 else 1.75
                add_box(parts, (0.98, 0.62, 0.44), (ac_x, y0 + 1.15, face_s * (d * 0.5 + 0.14)), TILE_PLASTER_CREAM, mat_atlas)
                add_box(parts, (0.42, 0.42, 0.06), (ac_x - 0.18, y0 + 1.15, face_s * (d * 0.5 + 0.37)), TILE_STEEL_DARK, mat_atlas)

        for side_s in (1.0, -1.0):
            fx = side_s * (w * 0.5)
            for wz in (-4.8, 0.0, 4.8):
                wtile = TILE_WINDOW_WARM if (fl + int(wz != 0)) % 3 == 0 else TILE_GLASS_DARK
                add_box(parts, (0.18, 1.58, 2.35), (fx - side_s * 0.10, y0 + 1.75, wz), wtile, mat_atlas)
                add_box(parts, (0.62, 0.18, 2.75), (fx + side_s * 0.20, y0 + 2.62, wz), TILE_CONCRETE_LIGHT, mat_atlas)
                add_box(parts, (0.34, 0.14, 2.55), (fx + side_s * 0.07, y0 + 0.94, wz), TILE_CONCRETE_LIGHT, mat_atlas)

    roof_y = 19.6
    add_box(parts, (w + 0.34, 0.35, d + 0.34), (0.0, roof_y + 0.175, 0.0), TILE_CONCRETE_LIGHT, mat_atlas)
    add_box(parts, (w + 0.12, 1.18, 0.34), (0.0, roof_y + 0.86, d * 0.5 - 0.12), TILE_PLASTER_CREAM, mat_atlas)
    add_box(parts, (w + 0.12, 1.18, 0.34), (0.0, roof_y + 0.86, -d * 0.5 + 0.12), TILE_PLASTER_CREAM, mat_atlas)
    add_box(parts, (0.34, 1.18, d + 0.12), (w * 0.5 - 0.12, roof_y + 0.86, 0.0), TILE_PLASTER_CREAM, mat_atlas)
    add_box(parts, (0.34, 1.18, d + 0.12), (-w * 0.5 + 0.12, roof_y + 0.86, 0.0), TILE_PLASTER_CREAM, mat_atlas)
    # Rooftop staircase room (chhader ghor)
    add_box(parts, (5.2, 2.85, 4.5), (-1.8, roof_y + 1.58, -2.4), TILE_PLASTER_CREAM, mat_atlas)
    add_box(parts, (5.7, 0.26, 5.0), (-1.8, roof_y + 3.08, -2.4), TILE_CONCRETE_LIGHT, mat_atlas)
    # Twin iconic Gazi-style sky-blue ribbed rooftop water tanks on steel legs!
    for tx in (3.5, 5.9):
        add_box(parts, (1.55, 0.80, 1.55), (tx, roof_y + 0.65, -3.2), TILE_STEEL_DARK, mat_atlas)
        add_cyl_y(parts, 0.88, 1.95, (tx, roof_y + 1.98, -3.2), TILE_WATER_TANK_BLUE, mat_atlas, segs=14)
        add_cyl_y(parts, 0.36, 0.26, (tx, roof_y + 3.04, -3.2), TILE_WATER_TANK_BLUE, mat_atlas, segs=10)

    obj = join_and_finalize(parts, "Dhaka_Apartment", smooth=False)
    build_collider_box("Dhaka_Apartment_COL", (w, 21.0, d), (0.0, 10.5, 0.0), mat_col)
    return obj


# ============================================================================
# 2. DHAKA SHOPPING MALL + SEPARATE ALPHA-BLENDED ATRIUM GLASS SHELL
# ============================================================================
def build_shopping_mall(mat_atlas, mat_glass, mat_col):
    parts = []
    glass_parts = []
    w, d = 21.4, 20.8

    # Grand dark granite podium + wide entrance steps
    add_box(parts, (w + 1.4, 0.50, d + 1.4), (0.0, 0.25, 0.0), TILE_CONCRETE_DARK, mat_atlas)
    add_box(parts, (13.0, 0.36, 3.6), (0.0, 0.44, d * 0.5 + 1.4), TILE_CONCRETE_LIGHT, mat_atlas)

    # Projecting champagne-aluminum porte-cochere canopy with glowing cyan rim + twin diagonal tension rods
    add_box(parts, (14.2, 0.56, 4.5), (0.0, 5.4, d * 0.5 + 1.75), TILE_ALUMINUM, mat_atlas)
    add_box(parts, (13.6, 0.24, 0.26), (0.0, 5.4, d * 0.5 + 4.02), TILE_SIGN_TEAL_GOLD, mat_atlas)
    for cx in (-5.8, -2.6, 2.6, 5.8):
        add_cyl_y(parts, 0.38, 4.95, (cx, 2.85, d * 0.5 + 3.1), TILE_ALUMINUM, mat_atlas, segs=12)

    # Recessed warmly-illuminated retail interior floor tiers (seen THROUGH Mall_Atrium_Glass!)
    add_box(parts, (w - 2.8, 20.8, d - 2.8), (0.0, 10.8, -0.5), TILE_WINDOW_WARM, mat_atlas)
    # Sculpted flanking architectural towers with vertical dark-glass window slits & champagne fins
    for sx in (-8.3, 8.3):
        add_box(parts, (4.8, 22.0, d), (sx, 11.4, 0.0), TILE_CONCRETE_LIGHT, mat_atlas)
        # Tall vertical tinted window strips inset into flanking towers
        add_box(parts, (2.2, 19.6, 0.22), (sx, 11.2, d * 0.5 + 0.02), TILE_GLASS_DARK, mat_atlas)
        add_box(parts, (2.2, 19.6, 0.22), (sx, 11.2, -d * 0.5 - 0.02), TILE_GLASS_DARK, mat_atlas)
        # Sculpted champagne-aluminum corner vertical louvers
        for fz in (-7.5, -2.5, 2.5, 7.5):
            add_box(parts, (0.42, 21.4, 0.52), (sx + (2.55 if sx > 0 else -2.55), 11.2, fz), TILE_ALUMINUM, mat_atlas)
        for fx_off in (-1.45, 1.45):
            add_box(parts, (0.34, 21.4, 0.45), (sx + fx_off, 11.2, d * 0.5 + 0.14), TILE_ALUMINUM, mat_atlas)

    # Horizontal metallic spandrel bands + subtle warm cornice accents across 5 retail levels
    for fl in range(6):
        fy = 0.50 + fl * 4.2
        add_box(parts, (w + 0.52, 0.58, d + 0.52), (0.0, fy, 0.0), TILE_ALUMINUM, mat_atlas)
        if fl in (1, 3, 5):
            add_box(parts, (12.4, 0.16, 0.26), (0.0, fy + 0.26, d * 0.5 + 0.28), TILE_SIGN_TEAL_GOLD, mat_atlas)

    # Sleek vertical aluminum curtain-wall mullions framing the central atrium glass
    for mx in (-5.6, -2.8, 0.0, 2.8, 5.6):
        add_box(parts, (0.26, 21.4, 0.36), (mx, 11.2, d * 0.5 + 0.08), TILE_STEEL_DARK, mat_atlas)
        add_box(parts, (0.26, 21.4, 0.36), (mx, 11.2, -d * 0.5 - 0.08), TILE_STEEL_DARK, mat_atlas)

    # Dramatic dark crown cornice, mechanical penthouse & massive backlit Dhaka Mall rooftop billboard!
    add_box(parts, (w + 0.7, 1.55, d + 0.7), (0.0, 22.6, 0.0), TILE_CONCRETE_DARK, mat_atlas)
    add_box(parts, (11.6, 2.6, 8.4), (0.0, 23.8, -2.0), TILE_CONCRETE_LIGHT, mat_atlas)
    add_box(parts, (15.2, 3.5, 0.62), (0.0, 24.8, d * 0.5 - 0.45), TILE_STEEL_DARK, mat_atlas)
    add_box(parts, (14.4, 2.8, 0.18), (0.0, 24.8, d * 0.5 - 0.08), TILE_SIGN_TEAL_GOLD, mat_atlas)

    # Separate Translucent Atrium Glass Curtain Shell (Renderer v3.0 alpha_glass_instanced_pipeline!)
    add_box(glass_parts, (11.6, 20.8, 0.14), (0.0, 11.2, d * 0.5 - 0.02), TILE_GLASS_DARK, mat_glass)
    add_box(glass_parts, (11.6, 20.8, 0.14), (0.0, 11.2, -d * 0.5 + 0.02), TILE_GLASS_DARK, mat_glass)
    add_box(glass_parts, (12.8, 0.12, 3.6), (0.0, 5.74, d * 0.5 + 1.75), TILE_GLASS_DARK, mat_glass)

    mall_obj = join_and_finalize(parts, "Shopping_Mall", smooth=False)
    glass_obj = join_and_finalize(glass_parts, "Mall_Atrium_Glass", smooth=False)
    build_collider_box("Shopping_Mall_COL", (w, 23.5, d), (0.0, 11.75, 0.0), mat_col)
    return mall_obj, glass_obj


# ============================================================================
# 3. CORNER SHOP LARGE (2-Story Bustling Dhaka Bazaar Market Block)
# ============================================================================
def build_corner_shop_large(mat_atlas, mat_col):
    parts = []
    w, d = 16.0, 14.8

    add_box(parts, (w + 0.5, 0.36, d + 0.7), (0.0, 0.18, 0.12), TILE_CONCRETE_DARK, mat_atlas)
    add_box(parts, (w, 4.2, d), (0.0, 2.46, 0.0), TILE_PLASTER_OCHRE, mat_atlas)
    add_box(parts, (w + 0.34, 0.34, d + 0.34), (0.0, 4.72, 0.0), TILE_CONCRETE_LIGHT, mat_atlas)
    add_box(parts, (w - 0.3, 3.9, d - 0.3), (0.0, 6.84, 0.0), TILE_PLASTER_CREAM, mat_atlas)
    add_box(parts, (w + 0.38, 0.36, d + 0.38), (0.0, 8.96, 0.0), TILE_CONCRETE_LIGHT, mat_atlas)
    # Rooftop parapet + water tank
    add_box(parts, (w, 0.96, 0.30), (0.0, 9.56, d * 0.5 - 0.14), TILE_PLASTER_OCHRE, mat_atlas)
    add_box(parts, (w, 0.96, 0.30), (0.0, 9.56, -d * 0.5 + 0.14), TILE_PLASTER_OCHRE, mat_atlas)
    add_box(parts, (0.30, 0.96, d), (w * 0.5 - 0.14, 9.56, 0.0), TILE_PLASTER_OCHRE, mat_atlas)
    add_box(parts, (0.30, 0.96, d), (-w * 0.5 + 0.14, 9.56, 0.0), TILE_PLASTER_OCHRE, mat_atlas)
    add_cyl_y(parts, 0.74, 1.50, (4.8, 9.88, -3.5), TILE_WATER_TANK_BLUE, mat_atlas, segs=12)

    # 3 Ground-floor Shop Bays: 2 corrugated rolling steel shutters + 1 open brightly lit counter!
    for i, bx in enumerate((-5.0, 0.0, 5.0)):
        add_box(parts, (0.56, 4.2, 0.48), (bx - 2.35, 2.46, d * 0.5 + 0.12), TILE_CONCRETE_LIGHT, mat_atlas)
        if i == 1:
            add_box(parts, (4.0, 3.1, 0.22), (bx, 1.95, d * 0.5 - 0.04), TILE_WINDOW_WARM, mat_atlas)
            add_box(parts, (4.1, 0.58, 0.44), (bx, 3.74, d * 0.5 + 0.14), TILE_SHUTTER_GREEN, mat_atlas)
            add_box(parts, (3.8, 0.96, 0.68), (bx, 0.86, d * 0.5 + 0.24), TILE_BRICK, mat_atlas)
        else:
            add_box(parts, (4.05, 3.35, 0.24), (bx, 2.02, d * 0.5 + 0.06), TILE_SHUTTER_GREEN, mat_atlas)
            add_box(parts, (4.12, 0.22, 0.34), (bx, 3.72, d * 0.5 + 0.14), TILE_STEEL_DARK, mat_atlas)
    add_box(parts, (0.56, 4.2, 0.48), (7.35, 2.46, d * 0.5 + 0.12), TILE_CONCRETE_LIGHT, mat_atlas)

    # Iconic Dhaka striped corrugated rain awning + diagonal steel bracket struts!
    add_box(parts, (w + 0.5, 0.14, 2.6), (0.0, 4.24, d * 0.5 + 1.25), TILE_AWNING_STRIPE, mat_atlas, rot_deg_xyz=(15.0, 0.0, 0.0))
    for stx in (-7.2, -2.4, 2.4, 7.2):
        add_box(parts, (0.10, 0.10, 2.1), (stx, 3.72, d * 0.5 + 0.95), TILE_STEEL_DARK, mat_atlas, rot_deg_xyz=(-24.0, 0.0, 0.0))

    # Full-width Dhaka Bazaar backlit signboard fascia box above the awning!
    add_box(parts, (w - 0.3, 1.45, 0.44), (0.0, 5.45, d * 0.5 + 0.28), TILE_STEEL_DARK, mat_atlas)
    add_box(parts, (w - 0.7, 1.15, 0.12), (0.0, 5.45, d * 0.5 + 0.52), TILE_SIGN_TEAL_GOLD, mat_atlas)

    # Upper-floor grilled windows + concrete rain chhajja hoods
    for wx in (-4.8, 0.0, 4.8):
        add_box(parts, (2.6, 1.78, 0.18), (wx, 7.28, d * 0.5 - 0.10), TILE_GLASS_DARK, mat_atlas)
        add_box(parts, (3.0, 0.18, 0.58), (wx, 8.26, d * 0.5 + 0.20), TILE_CONCRETE_LIGHT, mat_atlas)
    for sx in (-1.0, 1.0):
        for wz in (-3.6, 3.6):
            add_box(parts, (0.18, 1.65, 2.4), (sx * (w * 0.5 - 0.10), 7.22, wz), TILE_GLASS_DARK, mat_atlas)
            add_box(parts, (0.58, 0.18, 2.8), (sx * (w * 0.5 + 0.16), 8.15, wz), TILE_CONCRETE_LIGHT, mat_atlas)

    obj = join_and_finalize(parts, "Corner_Shop_Large", smooth=False)
    build_collider_box("Corner_Shop_Large_COL", (w, 9.8, d), (0.0, 4.9, 0.0), mat_col)
    return obj


# ============================================================================
# 4. CORNER SHOP SMALL (Vibrant Single-Story Dhaka Pharmacy / Grocery Store)
# ============================================================================
def build_corner_shop_small(mat_atlas, mat_col):
    parts = []
    w, d = 9.8, 8.8

    add_box(parts, (w + 0.5, 0.30, d + 0.75), (0.0, 0.15, 0.15), TILE_CONCRETE_DARK, mat_atlas)
    add_box(parts, (w, 3.7, d), (0.0, 2.15, 0.0), TILE_PLASTER_MINT, mat_atlas)
    add_box(parts, (w + 0.36, 0.32, d + 0.36), (0.0, 4.15, 0.0), TILE_CONCRETE_LIGHT, mat_atlas)
    # Recessed roof parapet walls
    add_box(parts, (w + 0.1, 0.58, 0.26), (0.0, 4.58, d * 0.5 - 0.12), TILE_PLASTER_CREAM, mat_atlas)
    add_box(parts, (w + 0.1, 0.58, 0.26), (0.0, 4.58, -d * 0.5 + 0.12), TILE_PLASTER_CREAM, mat_atlas)
    add_box(parts, (0.26, 0.58, d + 0.1), (w * 0.5 - 0.12, 4.58, 0.0), TILE_PLASTER_CREAM, mat_atlas)
    add_box(parts, (0.26, 0.58, d + 0.1), (-w * 0.5 + 0.12, 4.58, 0.0), TILE_PLASTER_CREAM, mat_atlas)

    # Open backlit storefront display counter + side corrugated steel shutter
    add_box(parts, (5.4, 2.78, 0.22), (-1.2, 1.72, d * 0.5 - 0.04), TILE_WINDOW_WARM, mat_atlas)
    add_box(parts, (5.4, 0.94, 0.65), (-1.2, 0.78, d * 0.5 + 0.22), TILE_BRICK, mat_atlas)
    add_box(parts, (2.45, 2.88, 0.20), (3.1, 1.75, d * 0.5 + 0.05), TILE_SHUTTER_GREEN, mat_atlas)

    # Sloped striped rain canopy + steel bracket arms + glowing header signboard
    add_box(parts, (w + 0.6, 0.12, 2.3), (0.0, 3.45, d * 0.5 + 1.12), TILE_AWNING_STRIPE, mat_atlas, rot_deg_xyz=(15.0, 0.0, 0.0))
    for stx in (-4.4, 0.0, 4.4):
        add_box(parts, (0.09, 0.09, 1.9), (stx, 3.00, d * 0.5 + 0.85), TILE_STEEL_DARK, mat_atlas, rot_deg_xyz=(-24.0, 0.0, 0.0))
    add_box(parts, (w - 0.2, 1.08, 0.38), (0.0, 4.50, d * 0.5 + 0.22), TILE_STEEL_DARK, mat_atlas)
    add_box(parts, (w - 0.6, 0.80, 0.12), (0.0, 4.50, d * 0.5 + 0.44), TILE_SIGN_TEAL_GOLD, mat_atlas)

    add_box(parts, (0.18, 1.48, 2.25), (w * 0.5 - 0.06, 2.25, 0.0), TILE_GLASS_DARK, mat_atlas)
    add_box(parts, (0.45, 0.55, 0.88), (-w * 0.5 - 0.16, 2.85, 1.4), TILE_PLASTER_CREAM, mat_atlas)

    obj = join_and_finalize(parts, "Corner_Shop_Small", smooth=False)
    build_collider_box("Corner_Shop_Small_COL", (w, 4.8, d), (0.0, 2.4, 0.0), mat_col)
    return obj


# ============================================================================
# 5. DHAKA POLICE THANA (Dhaka Metropolitan Police Station Landmark)
# ============================================================================
def build_dhaka_police_thana(mat_atlas, mat_col):
    parts = []
    w, d = 19.6, 16.8

    # Ceremonial stepped plinth & entry stairs
    add_box(parts, (w + 1.2, 0.55, d + 1.4), (0.0, 0.275, 0.2), TILE_CONCRETE_DARK, mat_atlas)
    add_box(parts, (10.8, 0.38, 3.0), (0.0, 0.46, d * 0.5 + 1.4), TILE_CONCRETE_LIGHT, mat_atlas)

    # Main 3-story civic station block
    add_box(parts, (w, 11.4, d), (0.0, 6.25, 0.0), TILE_PLASTER_CREAM, mat_atlas)
    # Iconic DMP Police Navy-Blue & Crimson-Red civic trim bands
    add_box(parts, (w + 0.38, 0.78, d + 0.38), (0.0, 4.45, 0.0), TILE_POLICE_NAVY, mat_atlas)
    add_box(parts, (w + 0.44, 0.28, d + 0.44), (0.0, 4.96, 0.0), TILE_POLICE_RED, mat_atlas)
    add_box(parts, (w + 0.42, 0.92, d + 0.42), (0.0, 12.10, 0.0), TILE_POLICE_NAVY, mat_atlas)
    # Recessed hollow rooftop parapet walls with crimson coping trim!
    add_box(parts, (w + 0.2, 0.72, 0.36), (0.0, 12.88, d * 0.5 - 0.14), TILE_POLICE_RED, mat_atlas)
    add_box(parts, (w + 0.2, 0.72, 0.36), (0.0, 12.88, -d * 0.5 + 0.14), TILE_POLICE_RED, mat_atlas)
    add_box(parts, (0.36, 0.72, d + 0.2), (w * 0.5 - 0.14, 12.88, 0.0), TILE_POLICE_RED, mat_atlas)
    add_box(parts, (0.36, 0.72, d + 0.2), (-w * 0.5 + 0.14, 12.88, 0.0), TILE_POLICE_RED, mat_atlas)

    # Grand 4-column front civic portico with square plinth bases & capitals
    add_box(parts, (10.6, 0.68, 4.0), (0.0, 5.18, d * 0.5 + 1.75), TILE_CONCRETE_LIGHT, mat_atlas)
    for px in (-4.4, -1.6, 1.6, 4.4):
        add_box(parts, (0.95, 0.36, 0.95), (px, 0.78, d * 0.5 + 3.2), TILE_CONCRETE_LIGHT, mat_atlas)
        add_cyl_y(parts, 0.38, 4.3, (px, 2.95, d * 0.5 + 3.2), TILE_PLASTER_CREAM, mat_atlas, segs=12)
        add_box(parts, (0.95, 0.30, 0.95), (px, 4.82, d * 0.5 + 3.2), TILE_CONCRETE_LIGHT, mat_atlas)
    add_box(parts, (5.2, 3.25, 0.24), (0.0, 2.18, d * 0.5 - 0.05), TILE_WINDOW_WARM, mat_atlas)

    # Backlit DMP Station Header Signboard on portico + stepped central roof pediment
    add_box(parts, (9.6, 1.32, 0.38), (0.0, 6.12, d * 0.5 + 3.55), TILE_POLICE_NAVY, mat_atlas)
    add_box(parts, (9.0, 0.92, 0.12), (0.0, 6.12, d * 0.5 + 3.76), TILE_SIGN_TEAL_GOLD, mat_atlas)
    add_box(parts, (8.8, 2.3, 1.25), (0.0, 13.85, d * 0.5 - 0.4), TILE_PLASTER_CREAM, mat_atlas)
    add_box(parts, (7.8, 1.45, 0.18), (0.0, 13.85, d * 0.5 + 0.26), TILE_POLICE_NAVY, mat_atlas)

    # Armed guard watch booth beside front portico
    add_box(parts, (2.25, 2.85, 2.25), (7.8, 1.98, d * 0.5 + 1.45), TILE_POLICE_NAVY, mat_atlas)
    add_box(parts, (2.60, 0.30, 2.60), (7.8, 3.50, d * 0.5 + 1.45), TILE_POLICE_RED, mat_atlas)
    add_box(parts, (1.65, 1.05, 2.35), (7.8, 2.38, d * 0.5 + 1.45), TILE_WINDOW_WARM, mat_atlas)

    # Structured civic windows with sunshades across floors 2 & 3
    for fy in (6.6, 10.1):
        for wx in (-6.8, -3.4, 0.0, 3.4, 6.8):
            add_box(parts, (2.05, 1.88, 0.18), (wx, fy, d * 0.5 - 0.05), TILE_GLASS_DARK, mat_atlas)
            add_box(parts, (2.45, 0.18, 0.54), (wx, fy + 1.04, d * 0.5 + 0.22), TILE_CONCRETE_LIGHT, mat_atlas)
            add_box(parts, (2.05, 1.88, 0.18), (wx, fy, -d * 0.5 + 0.05), TILE_GLASS_DARK, mat_atlas)

    # Rooftop flagpole + twin glowing blue/red Dhaka Police beacons!
    add_cyl_y(parts, 0.09, 5.4, (0.0, 16.6, d * 0.5 - 0.5), TILE_ALUMINUM, mat_atlas, segs=8)
    add_cyl_y(parts, 0.44, 0.62, (-3.8, 13.5, d * 0.5 - 0.5), TILE_WATER_TANK_BLUE, mat_atlas, segs=12)
    add_cyl_y(parts, 0.44, 0.62, (3.8, 13.5, d * 0.5 - 0.5), TILE_POLICE_RED, mat_atlas, segs=12)

    obj = join_and_finalize(parts, "Dhaka_Police_Thana", smooth=False)
    build_collider_box("Dhaka_Police_Thana_COL", (w, 14.5, d), (0.0, 7.25, 0.0), mat_col)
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


def render_dhaka_showcase_preview(png_path):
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
    # Clean, unobstructed wide showcase framing every single Dhaka building completely!
    placements = {
        "Dhaka_Apartment": sp(-40.0, 0.0, -4.0),
        "Shopping_Mall": sp(-15.5, 0.0, -6.0),
        "Mall_Atrium_Glass": sp(-15.5, 0.0, -6.0),
        "Dhaka_Police_Thana": sp(11.5, 0.0, -5.0),
        "Corner_Shop_Large": sp(36.0, 0.0, -1.0),
        "Corner_Shop_Small": sp(28.0, 0.0, 18.0),
    }
    for name, loc in placements.items():
        if name in bpy.data.objects:
            bpy.data.objects[name].location = loc

    world = bpy.data.worlds.new("DhakaStudioWorld")
    scene.world = world
    bg = world.node_tree.nodes.get("Background") if world.node_tree else None
    if bg:
        bg.inputs[0].default_value = (0.30, 0.48, 0.76, 1.0)
        bg.inputs[1].default_value = 0.75

    temp_objs = []
    bm = bmesh.new()
    bmesh.ops.create_grid(bm, x_segments=1, y_segments=1, size=180.0)
    floor_mat = make_simple_mat("StudioRoad", (0.14, 0.15, 0.17), roughness=0.72)
    floor = link_mesh_obj("_PreviewFloor", bm, floor_mat)
    temp_objs.append(floor)

    sun_data = bpy.data.lights.new("DhakaSun", type="SUN")
    sun_data.energy = 4.6
    sun_data.color = (1.0, 0.86, 0.68)
    sun = bpy.data.objects.new("DhakaSun", sun_data)
    sun.rotation_euler = Euler((math.radians(44.0), math.radians(-22.0), math.radians(34.0)), "XYZ")
    bpy.context.collection.objects.link(sun)
    temp_objs.append(sun)

    fill_data = bpy.data.lights.new("SkyFill", type="AREA")
    fill_data.energy = 9000.0
    fill_data.size = 55.0
    fill_data.color = (0.62, 0.78, 1.0)
    fill = bpy.data.objects.new("SkyFill", fill_data)
    fill.location = sp(-28.0, 34.0, 58.0)
    fill.rotation_euler = Euler((math.radians(52.0), 0.0, math.radians(-18.0)), "XYZ")
    bpy.context.collection.objects.link(fill)
    temp_objs.append(fill)

    cam_data = bpy.data.cameras.new("StudioCam")
    cam_data.lens = 28.0
    cam_data.clip_end = 600.0
    cam = bpy.data.objects.new("StudioCam", cam_data)
    cam.location = sp(-1.0, 21.0, 82.0)
    direction = sp(-1.0, 10.0, -2.0) - cam.location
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


def build_dhaka_buildings_kit(preview_dir=None):
    reset_scene()
    img_a, img_orm, img_e = generate_dhaka_building_pbr_atlas()
    mat_atlas = make_atlas_material(img_a, img_orm, img_e)
    mat_glass = make_simple_mat("Mall_Atrium_Glass_Mat", (0.28, 0.56, 0.76), metallic=0.15, roughness=0.06, coat=1.0, alpha=0.34)
    mat_col = make_simple_mat("Collider_Mat", (0.2, 0.8, 0.2), roughness=0.9)

    build_dhaka_apartment(mat_atlas, mat_col)
    build_shopping_mall(mat_atlas, mat_glass, mat_col)
    build_corner_shop_large(mat_atlas, mat_col)
    build_corner_shop_small(mat_atlas, mat_col)
    build_dhaka_police_thana(mat_atlas, mat_col)

    blend_path = os.path.join(OUT_BLEND_DIR, "dhaka_buildings.blend")
    glb_path = os.path.join(OUT_MODELS_DIR, "dhaka_buildings.glb")
    bpy.ops.wm.save_as_mainfile(filepath=blend_path)
    export_glb(glb_path)

    if preview_dir:
        os.makedirs(preview_dir, exist_ok=True)
        render_dhaka_showcase_preview(os.path.join(preview_dir, "dhaka_buildings_preview.png"))


if __name__ == "__main__":
    pdir = parse_cli_preview_dir()
    build_dhaka_buildings_kit(preview_dir=pdir)
    print("[Dhaka Blender Studio] Phase 1 Day 7 Dhaka Buildings Kit + PBR Atlas complete!")
