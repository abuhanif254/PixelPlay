"""
Spielcade Engine v3.0 — Dhaka Horizon Blender 5.3 Parks, Playgrounds & Urban Details Kit (Day 9)
(`tools/blender/build_dhaka_parks_and_details.py`)

Generates:
  1. 1024x1024 16-tile Parks & Urban Details PBR Atlas (`assets-raw/dhaka-horizon/textures/`):
     - `dhaka_parks_albedo.png`
     - `dhaka_parks_orm.png`
     - `dhaka_parks_emissive.png`
  2. Triangulated, MikkTSpace-ready glTF 2.0 pack (`assets-raw/dhaka-horizon/models/dhaka_parks.glb`):
     - `Football_Goalpost`       (Full 7.3m x 2.44m white steel football goalpost w/ rear stanchions & 3D goal net)
     - `Cricket_Pitch_Set`       (Rolled clay Dhaka maidan cricket pitch, white crease markings & 6 wooden stumps + bails)
     - `Park_Boundary_Wall`      (14m modular Dhaka red-brick + cream plaster park wall w/ iron spearhead railing)
     - `Park_Gazebo`             (Octagonal Dhaka Ramna park shade pavilion w/ terracotta roof, pillars & timber seating)
     - `Boulevard_Median_Island` (18m arterial central divider w/ B&W striped curbs, flowering shrubs & twin LED lamp)
     - `Dhaka_Utility_Pole`      (Concrete Dhaka utility pole w/ crossarms, ceramic insulators, transformer & cable loops)
     - `Bus_Stop_Shelter`        (Curved Dhaka passenger shelter w/ steel frame, backlit route board, bench & bollards)
     - `Dhaka_Clock_Tower`       (Iconic Dhaka brick-and-cream heritage clock tower w/ 4 glowing dials & cupola dome)
     + `_COL` collision envelopes for all solid park & street structures!

Usage:
  & "C:\\Program Files\\Blender Foundation\\Blender 5.3\\blender.exe" --background --python tools/blender/build_dhaka_parks_and_details.py -- --preview-dir "C:\\path\\to\\previews"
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

# 4x4 Parks & Urban Details PBR Atlas Tiles (tx, ty)
TILE_WHITE_STEEL = (0, 0)
TILE_GOAL_NET = (1, 0)
TILE_CLAY_PITCH = (2, 0)
TILE_STUMP_WOOD = (3, 0)

TILE_RED_BRICK = (0, 1)
TILE_CREAM_PLASTER = (1, 1)
TILE_IRON_GREEN = (2, 1)
TILE_TERRACOTTA_ROOF = (3, 1)

TILE_CURB_BW = (0, 2)
TILE_FLOWER_SHRUB = (1, 2)
TILE_CONCRETE_POLE = (2, 2)
TILE_TRANSFORMER_GREY = (3, 2)

TILE_BUS_BLUE_ROOF = (0, 3)
TILE_ROUTE_BOARD = (1, 3)
TILE_CLOCK_DIAL = (2, 3)
TILE_WARM_LAMP = (3, 3)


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


def generate_parks_pbr_atlas():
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
                    n1 = hash2(lx // 2 + tx * 79, ly // 2 + ty * 113)
                    n2 = hash2(lx // 5 + tx * 37, ly // 5 + ty * 61)
                    grit = (n1 - 0.5) * 0.07 + (n2 - 0.5) * 0.06

                    r, g, b = 0.72, 0.72, 0.72
                    ao, rough, metal = 0.92, 0.76, 0.02
                    er, eg, eb = 0.0, 0.0, 0.0

                    if key == TILE_WHITE_STEEL:
                        r = 0.91 + grit * 0.3
                        g = 0.92 + grit * 0.3
                        b = 0.94 + grit * 0.3
                        ao, rough, metal = 0.95, 0.34, 0.55
                    elif key == TILE_GOAL_NET:
                        # Crisp white diamond-mesh rope net texture
                        d1 = abs(((u * 14.0 + v * 14.0) % 1.0) - 0.5)
                        d2 = abs(((u * 14.0 - v * 14.0 + 20.0) % 1.0) - 0.5)
                        rope = (d1 < 0.085) or (d2 < 0.085)
                        if rope:
                            r, g, b = 0.95, 0.96, 0.97
                            ao, rough = 0.94, 0.78
                        else:
                            r, g, b = 0.62, 0.68, 0.64
                            ao, rough = 0.72, 0.90
                    elif key == TILE_CLAY_PITCH:
                        # Rolled ochre Dhaka maidan clay cricket pitch w/ bright white batting creases!
                        crease_end = (0.08 < v < 0.105) or (0.895 < v < 0.92) or (0.15 < v < 0.168) or (0.832 < v < 0.85)
                        side_line = (u < 0.06 or u > 0.94) and (0.08 < v < 0.168 or 0.832 < v < 0.92)
                        if crease_end or side_line:
                            r, g, b = 0.94, 0.94, 0.92
                            ao, rough = 0.95, 0.85
                        else:
                            wear = math.sin(u * 26.0) * 0.03 + grit
                            r = 0.66 + wear
                            g = 0.54 + wear * 0.85
                            b = 0.36 + wear * 0.6
                            ao, rough = 0.90, 0.92
                    elif key == TILE_STUMP_WOOD:
                        grain = math.sin(v * 50.0) * 0.04
                        r, g, b = 0.82 + grain, 0.64 + grain * 0.7, 0.34 + grain * 0.4
                        ao, rough = 0.92, 0.56
                    elif key == TILE_RED_BRICK:
                        rows, cols = 10.0, 5.0
                        ri = int(v * rows)
                        sh = 0.5 if (ri % 2 == 1) else 0.0
                        bu = (u * cols + sh) % 1.0
                        bv = (v * rows) % 1.0
                        if bv < 0.11 or bu < 0.065:
                            r, g, b = 0.66 + grit, 0.63 + grit, 0.58 + grit
                            ao, rough = 0.76, 0.92
                        else:
                            bid = hash2(int(u * cols + sh), ri)
                            r = 0.60 + 0.13 * bid + grit
                            g = 0.24 + 0.07 * bid + grit * 0.6
                            b = 0.16 + 0.05 * bid + grit * 0.5
                            ao, rough = 0.92, 0.84
                    elif key == TILE_CREAM_PLASTER:
                        stain = 1.0 - 0.12 * math.exp(-((1.0 - v) * 6.0))
                        r = (0.88 + grit * 0.6) * stain
                        g = (0.84 + grit * 0.6) * stain
                        b = (0.76 + grit * 0.5) * stain
                        ao, rough = 0.92, 0.82
                    elif key == TILE_IRON_GREEN:
                        r, g, b = 0.11 + grit * 0.3, 0.26 + grit * 0.4, 0.18 + grit * 0.3
                        ao, rough, metal = 0.88, 0.42, 0.76
                    elif key == TILE_TERRACOTTA_ROOF:
                        # Scalloped Bangladeshi terracotta roof tiles!
                        ridge = 0.82 + 0.18 * math.sin(u * 48.0)
                        step = 0.86 if ((v * 10.0) % 1.0) < 0.14 else 1.0
                        r = (0.68 + grit * 0.5) * ridge * step
                        g = (0.28 + grit * 0.4) * ridge * step
                        b = (0.16 + grit * 0.3) * ridge * step
                        ao, rough = 0.88 * step, 0.78
                    elif key == TILE_CURB_BW:
                        stripe = int(u * 4.0) % 2
                        if stripe == 0:
                            r, g, b = 0.90 + grit * 0.4, 0.89 + grit * 0.4, 0.86 + grit * 0.4
                        else:
                            r, g, b = 0.13 + grit * 0.3, 0.135 + grit * 0.3, 0.145 + grit * 0.3
                        ao, rough = 0.90, 0.84
                    elif key == TILE_FLOWER_SHRUB:
                        # Lush tropical green boulevard hedges speckled with Dhaka marigold & hibiscus blooms!
                        leaf = hash2(lx // 4, ly // 4)
                        bloom = hash2(lx // 7 + 19, ly // 7 + 31)
                        if bloom > 0.86:
                            # Vibrant marigold orange-gold
                            r, g, b = 0.92, 0.48, 0.08
                        elif bloom > 0.78:
                            # Hibiscus crimson-pink
                            r, g, b = 0.84, 0.16, 0.24
                        else:
                            r = 0.12 + leaf * 0.10
                            g = 0.34 + leaf * 0.22
                            b = 0.11 + leaf * 0.08
                        ao, rough, metal = 0.88, 0.94, 0.0
                    elif key == TILE_CONCRETE_POLE:
                        ring = 0.88 if abs(((v * 16.0) % 1.0) - 0.5) > 0.45 else 1.0
                        r = (0.62 + grit) * ring
                        g = (0.61 + grit) * ring
                        b = (0.58 + grit) * ring
                        ao, rough = 0.88 * ring, 0.86
                    elif key == TILE_TRANSFORMER_GREY:
                        fin = 0.76 + 0.24 * math.sin(u * 64.0)
                        r = (0.34 + grit * 0.5) * fin
                        g = (0.37 + grit * 0.5) * fin
                        b = (0.40 + grit * 0.5) * fin
                        ao, rough, metal = 0.86 * fin, 0.46, 0.72
                    elif key == TILE_BUS_BLUE_ROOF:
                        wave = 0.82 + 0.18 * math.sin(u * 72.0)
                        r = (0.10 + grit * 0.3) * wave
                        g = (0.34 + grit * 0.4) * wave
                        b = (0.64 + grit * 0.4) * wave
                        ao, rough, metal = 0.90 * wave, 0.38, 0.65
                    elif key == TILE_ROUTE_BOARD:
                        # Backlit Dhaka Metro/Bus Route Signboard (emerald + amber route lines!)
                        border = (u < 0.06 or u > 0.94 or v < 0.08 or v > 0.92)
                        if border:
                            r, g, b = 0.12, 0.14, 0.18
                            ao, rough, metal = 0.90, 0.40, 0.7
                        elif v > 0.72:
                            r, g, b = 0.06, 0.52, 0.34
                            er, eg, eb = 0.08, 0.45, 0.30
                            ao, rough = 0.95, 0.25
                        else:
                            # Transit map lines
                            r, g, b = 0.92, 0.94, 0.96
                            if abs(v - 0.46) < 0.035 or abs(u - 0.48) < 0.03:
                                r, g, b = 0.88, 0.22, 0.18
                            elif abs(v - 0.28) < 0.03:
                                r, g, b = 0.12, 0.56, 0.86
                            er, eg, eb = r * 0.55, g * 0.55, b * 0.55
                            ao, rough = 0.96, 0.24
                    elif key == TILE_CLOCK_DIAL:
                        # Glowing Golden-Hour Heritage Dhaka Clock Face w/ Roman ticks & hands!
                        dx = u - 0.5
                        dy = v - 0.5
                        dist = math.sqrt(dx * dx + dy * dy)
                        ang = math.atan2(dy, dx)
                        if dist > 0.45:
                            r, g, b = 0.22, 0.18, 0.12
                            ao, rough, metal = 0.86, 0.42, 0.65
                        elif dist > 0.40:
                            r, g, b = 0.76, 0.62, 0.26
                            ao, rough, metal = 0.92, 0.32, 0.78
                        else:
                            # Cream glowing clock face
                            r, g, b = 0.96, 0.92, 0.80
                            er, eg, eb = 0.85, 0.76, 0.52
                            # 12 hour tick marks
                            tick_a = abs(((ang + math.pi) / (math.pi / 6.0)) % 1.0 - 0.5)
                            is_tick = (0.31 < dist < 0.38) and tick_a > 0.42
                            # Clock hands (set to 10:10 iconic pose!)
                            h_hand = (dist < 0.24 and abs(ang - 2.55) < 0.08)
                            m_hand = (dist < 0.34 and abs(ang - 0.52) < 0.055)
                            if is_tick or h_hand or m_hand or dist < 0.04:
                                r, g, b = 0.10, 0.10, 0.12
                                er, eg, eb = 0.0, 0.0, 0.0
                            ao, rough = 0.96, 0.22
                    elif key == TILE_WARM_LAMP:
                        r, g, b = 1.0, 0.94, 0.78
                        er, eg, eb = 1.0, 0.88, 0.62
                        ao, rough = 1.0, 0.16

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

    alb_img, _ = save_img("dhaka_parks_albedo", albedo_px, "sRGB")
    orm_img, _ = save_img("dhaka_parks_orm", orm_px, "Non-Color")
    emi_img, _ = save_img("dhaka_parks_emissive", emissive_px, "sRGB")
    print("[Dhaka Blender Studio] Generated 1024x1024 Dhaka Parks & Urban Details PBR Atlas")
    return alb_img, orm_img, emi_img


def create_atlas_material(alb_img, orm_img, emi_img):
    mat = bpy.data.materials.new("Dhaka_Parks_Atlas_Mat")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Specular IOR Level"].default_value = 0.30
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
    bsdf.inputs["Emission Strength"].default_value = 1.65
    return mat


def create_col_material():
    mat = bpy.data.materials.new("Collider_Mat")
    mat.use_nodes = True
    return mat


def map_box_uv_to_tile(obj, tile):
    mesh = obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    uv_layer = bm.loops.layers.uv.verify()
    tx, ty = tile
    pad = 0.008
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


def add_cyl(parts, r_bot, r_top, height, center_xyz, tile, mat, segs=10, rot_deg=(0.0, 0.0, 0.0)):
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


def add_beam(parts, p0_sp, p1_sp, r0, r1, tile, mat, segs=8):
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


def add_shrub_blob(parts, radius_xyz, center_xyz, tile, mat, subdivs=2, seed=1):
    bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=subdivs, radius=1.0, location=sp(*center_xyz))
    obj = bpy.context.active_object
    rx, ry, rz = radius_xyz
    mesh = obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    for i, v in enumerate(bm.verts):
        jitter = 0.78 + 0.42 * hash2(i * 13 + seed * 47, seed * 71 + i)
        v.co.x *= rx * jitter
        v.co.y *= rz * jitter
        v.co.z *= ry * jitter
    bm.to_mesh(mesh)
    bm.free()
    obj.data.materials.append(mat)
    map_box_uv_to_tile(obj, tile)
    parts.append(obj)
    return obj


def join_and_finalize(parts, name, smooth=False):
    bpy.ops.object.select_all(action="DESELECT")
    for p in parts:
        p.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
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


def build_col(name, size_xyz, center_xyz, mat_col):
    bpy.ops.mesh.primitive_cube_add(size=1.0, location=sp(*center_xyz))
    obj = bpy.context.active_object
    obj.name = name
    obj.scale = sp_size(*size_xyz)
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    obj.data.materials.append(mat_col)
    return obj


# ============================================================================
# 1. FULL-SCALE DHAKA FOOTBALL GOALPOST (with 3D Netting Lattice!)
# ============================================================================
def build_football_goalpost(mat, mat_col):
    parts = []
    half_w = 3.66
    goal_h = 2.44
    depth_top = 1.15
    depth_bot = 2.10
    r_post = 0.07

    # Main front posts + crossbar
    add_beam(parts, (-half_w, 0.0, 0.0), (-half_w, goal_h, 0.0), r_post, r_post, TILE_WHITE_STEEL, mat, segs=8)
    add_beam(parts, (half_w, 0.0, 0.0), (half_w, goal_h, 0.0), r_post, r_post, TILE_WHITE_STEEL, mat, segs=8)
    add_beam(parts, (-half_w - 0.05, goal_h, 0.0), (half_w + 0.05, goal_h, 0.0), r_post, r_post, TILE_WHITE_STEEL, mat, segs=8)

    # Rear net support stanchions & bottom ground rail
    for sx in (-half_w, half_w):
        add_beam(parts, (sx, goal_h, 0.0), (sx, goal_h - 0.05, -depth_top), 0.045, 0.045, TILE_WHITE_STEEL, mat, segs=6)
        add_beam(parts, (sx, goal_h - 0.05, -depth_top), (sx, 0.05, -depth_bot), 0.045, 0.045, TILE_WHITE_STEEL, mat, segs=6)
        add_beam(parts, (sx, 0.05, 0.0), (sx, 0.05, -depth_bot), 0.045, 0.045, TILE_WHITE_STEEL, mat, segs=6)
    add_beam(parts, (-half_w, goal_h - 0.05, -depth_top), (half_w, goal_h - 0.05, -depth_top), 0.04, 0.04, TILE_WHITE_STEEL, mat, segs=6)
    add_beam(parts, (-half_w, 0.05, -depth_bot), (half_w, 0.05, -depth_bot), 0.045, 0.045, TILE_WHITE_STEEL, mat, segs=6)

    # Crisscross 3D rope goal net ribs (looks crisp & authentic from every camera angle!)
    for i in range(11):
        u = -half_w + (i / 10.0) * (half_w * 2.0)
        add_beam(parts, (u, goal_h, 0.0), (u, goal_h - 0.05, -depth_top), 0.015, 0.015, TILE_GOAL_NET, mat, segs=4)
        add_beam(parts, (u, goal_h - 0.05, -depth_top), (u, 0.05, -depth_bot), 0.015, 0.015, TILE_GOAL_NET, mat, segs=4)
    for j in range(1, 5):
        t = j / 5.0
        ny = goal_h * (1.0 - t) + 0.05 * t
        nz = -depth_top * (1.0 - t) - depth_bot * t
        add_beam(parts, (-half_w, ny, nz), (half_w, ny, nz), 0.014, 0.014, TILE_GOAL_NET, mat, segs=4)
    # Side net vertical & horizontal cords
    for sx in (-half_w, half_w):
        for k in range(1, 4):
            t = k / 4.0
            add_beam(parts, (sx, goal_h * (1.0 - t), 0.0), (sx, goal_h * (1.0 - t), -depth_top - t * (depth_bot - depth_top)), 0.014, 0.014, TILE_GOAL_NET, mat, segs=4)

    obj = join_and_finalize(parts, "Football_Goalpost", smooth=False)
    build_col("Football_Goalpost_COL", (7.4, 2.5, 2.2), (0.0, 1.25, -1.05), mat_col)
    return obj


# ============================================================================
# 2. DHAKA MAIDAN CRICKET PITCH & WOODEN STUMPS SET
# ============================================================================
def build_cricket_pitch_set(mat):
    parts = []
    # Rolled ochre clay wicket turf strip (18m x 2.8m) with crisp painted batting creases!
    add_box(parts, (2.85, 0.05, 18.2), (0.0, 0.025, 0.0), TILE_CLAY_PITCH, mat)
    # Two sets of 3 wooden stumps + bails at both ends (z = +7.4m & z = -7.4m)
    for sz in (-7.4, 7.4):
        for sx in (-0.11, 0.0, 0.11):
            add_cyl(parts, 0.024, 0.022, 0.72, (sx, 0.38, sz), TILE_STUMP_WOOD, mat, segs=6)
        add_box(parts, (0.24, 0.025, 0.025), (0.0, 0.75, sz), TILE_WHITE_STEEL, mat)
    # Four bright playground corner boundary flags/cones
    for fx in (-8.5, 8.5):
        for fz in (-10.5, 10.5):
            add_cyl(parts, 0.18, 0.04, 0.42, (fx, 0.21, fz), TILE_TERRACOTTA_ROOF, mat, segs=6)

    return join_and_finalize(parts, "Cricket_Pitch_Set", smooth=False)


# ============================================================================
# 3. DHAKA PARK / COMPOUND BOUNDARY WALL (Red Brick + Iron Spearhead Fence)
# ============================================================================
def build_park_boundary_wall(mat, mat_col):
    parts = []
    wall_len = 14.0
    # Continuous red-brick plinth + cream plaster mid-band + concrete coping ledge
    add_box(parts, (wall_len, 0.42, 0.36), (0.0, 0.21, 0.0), TILE_RED_BRICK, mat)
    add_box(parts, (wall_len, 0.62, 0.28), (0.0, 0.73, 0.0), TILE_CREAM_PLASTER, mat)
    add_box(parts, (wall_len + 0.08, 0.10, 0.38), (0.0, 1.09, 0.0), TILE_CONCRETE_POLE, mat)

    # 3 Masonry Brick Pillars with pyramid concrete caps
    for px in (-wall_len * 0.5, 0.0, wall_len * 0.5):
        add_box(parts, (0.56, 2.05, 0.56), (px, 1.025, 0.0), TILE_RED_BRICK, mat)
        add_box(parts, (0.68, 0.14, 0.68), (px, 2.10, 0.0), TILE_CONCRETE_POLE, mat)
        add_cyl(parts, 0.34, 0.05, 0.20, (px, 2.26, 0.0), TILE_CONCRETE_POLE, mat, segs=4)

    # Wrought-iron upper security railing between pillars (rails + spear pickets!)
    for bay_x in (-wall_len * 0.25, wall_len * 0.25):
        bay_w = wall_len * 0.5 - 0.56
        add_box(parts, (bay_w, 0.05, 0.05), (bay_x, 1.24, 0.0), TILE_IRON_GREEN, mat)
        add_box(parts, (bay_w, 0.05, 0.05), (bay_x, 1.84, 0.0), TILE_IRON_GREEN, mat)
        for p in range(13):
            ux = bay_x - bay_w * 0.46 + (p / 12.0) * (bay_w * 0.92)
            add_box(parts, (0.035, 0.86, 0.035), (ux, 1.56, 0.0), TILE_IRON_GREEN, mat)

    obj = join_and_finalize(parts, "Park_Boundary_Wall", smooth=False)
    build_col("Park_Boundary_Wall_COL", (14.4, 2.1, 0.6), (0.0, 1.05, 0.0), mat_col)
    return obj


# ============================================================================
# 4. OCTAGONAL DHAKA PARK GAZEBO / SHADE PAVILION
# ============================================================================
def build_park_gazebo(mat, mat_col):
    parts = []
    # Stepped octagonal plinth base
    add_cyl(parts, 3.65, 3.55, 0.24, (0.0, 0.12, 0.0), TILE_CONCRETE_POLE, mat, segs=8)
    add_cyl(parts, 3.25, 3.20, 0.24, (0.0, 0.36, 0.0), TILE_RED_BRICK, mat, segs=8)

    # 8 Chamfered cream-plaster columns with brick bases & capitals + low perimeter seating
    for i in range(8):
        a = (i / 8.0) * math.tau + math.pi / 8.0
        px, pz = math.cos(a) * 2.75, math.sin(a) * 2.75
        add_box(parts, (0.34, 0.55, 0.34), (px, 0.75, pz), TILE_RED_BRICK, mat)
        add_cyl(parts, 0.14, 0.12, 2.35, (px, 2.20, pz), TILE_CREAM_PLASTER, mat, segs=8)
        add_box(parts, (0.34, 0.16, 0.34), (px, 3.42, pz), TILE_CREAM_PLASTER, mat)
        # Interior bench segments (leave 2 opposite sides open as entry walkways!)
        if i % 4 != 0:
            a2 = ((i + 1) / 8.0) * math.tau + math.pi / 8.0
            mx = (math.cos(a) + math.cos(a2)) * 0.5 * 2.35
            mz = (math.sin(a) + math.sin(a2)) * 0.5 * 2.35
            yaw_deg = math.degrees(math.atan2(mx, mz))
            add_box(parts, (1.65, 0.10, 0.48), (mx, 0.92, mz), TILE_STUMP_WOOD, mat, rot_deg=(0.0, yaw_deg, 0.0))

    # Decorative octagonal roof fascia & tiered terracotta pagoda dome with finial spire
    add_cyl(parts, 3.45, 3.35, 0.26, (0.0, 3.60, 0.0), TILE_CREAM_PLASTER, mat, segs=8)
    add_cyl(parts, 3.95, 1.35, 1.45, (0.0, 4.44, 0.0), TILE_TERRACOTTA_ROOF, mat, segs=8)
    add_cyl(parts, 1.48, 0.10, 0.92, (0.0, 5.56, 0.0), TILE_TERRACOTTA_ROOF, mat, segs=8)
    add_cyl(parts, 0.14, 0.04, 0.55, (0.0, 6.24, 0.0), TILE_WARM_LAMP, mat, segs=6)

    obj = join_and_finalize(parts, "Park_Gazebo", smooth=False)
    build_col("Park_Gazebo_COL", (6.2, 4.5, 6.2), (0.0, 2.25, 0.0), mat_col)
    return obj


# ============================================================================
# 5. BOULEVARD MEDIAN PLANTER ISLAND + TWIN LED STREETLAMP
# ============================================================================
def build_boulevard_median_island(mat):
    parts = []
    # Raised black-and-white striped Dhaka divider curb bed (16m long along Z, 1.5m wide)
    add_box(parts, (1.48, 0.28, 16.0), (0.0, 0.14, 0.0), TILE_CURB_BW, mat)
    add_cyl(parts, 0.74, 0.74, 0.28, (0.0, 0.14, 8.0), TILE_CURB_BW, mat, segs=8)
    add_cyl(parts, 0.74, 0.74, 0.28, (0.0, 0.14, -8.0), TILE_CURB_BW, mat, segs=8)

    # Lush flowering Dhaka marigold & hibiscus hedge mounds along the planter island
    for i, sz in enumerate((-6.2, -3.8, -1.6, 1.6, 3.8, 6.2)):
        add_shrub_blob(parts, (0.58, 0.44 + (i % 2) * 0.12, 1.15), (0.0, 0.46, sz), TILE_FLOWER_SHRUB, mat, subdivs=2, seed=50 + i)

    # Central sculpted twin-arm modern Dhaka LED Boulevard Streetlamp!
    add_cyl(parts, 0.22, 0.16, 0.65, (0.0, 0.58, 0.0), TILE_CONCRETE_POLE, mat, segs=8)
    add_cyl(parts, 0.13, 0.09, 6.8, (0.0, 4.25, 0.0), TILE_IRON_GREEN, mat, segs=8)
    for side in (-1.0, 1.0):
        add_beam(parts, (0.0, 7.25, 0.0), (side * 1.95, 7.95, 0.0), 0.055, 0.04, TILE_IRON_GREEN, mat, segs=6)
        add_box(parts, (0.68, 0.14, 0.34), (side * 2.10, 7.94, 0.0), TILE_IRON_GREEN, mat)
        add_box(parts, (0.54, 0.06, 0.24), (side * 2.10, 7.86, 0.0), TILE_WARM_LAMP, mat)

    return join_and_finalize(parts, "Boulevard_Median_Island", smooth=False)


# ============================================================================
# 6. AUTHENTIC DHAKA CONCRETE POWER UTILITY POLE + TRANSFORMER
# ============================================================================
def build_dhaka_utility_pole(mat, mat_col):
    parts = []
    # Tapered octagonal concrete utility pole (9.2m tall)
    add_cyl(parts, 0.22, 0.13, 9.2, (0.0, 4.6, 0.0), TILE_CONCRETE_POLE, mat, segs=8)
    # Dual galvanized steel crossarms + ceramic insulators
    for hy, w in ((8.55, 2.3), (7.55, 1.95)):
        add_box(parts, (w, 0.10, 0.10), (0.0, hy, 0.0), TILE_TRANSFORMER_GREY, mat)
        add_beam(parts, (0.0, hy - 0.55, 0.0), (-w * 0.34, hy, 0.0), 0.025, 0.025, TILE_TRANSFORMER_GREY, mat, segs=4)
        add_beam(parts, (0.0, hy - 0.55, 0.0), (w * 0.34, hy, 0.0), 0.025, 0.025, TILE_TRANSFORMER_GREY, mat, segs=4)
        for ix in (-w * 0.44, -w * 0.18, w * 0.18, w * 0.44):
            add_cyl(parts, 0.055, 0.045, 0.18, (ix, hy + 0.12, 0.0), TILE_WHITE_STEEL, mat, segs=6)

    # Iconic pole-mounted cylindrical distribution transformer + breaker junction box + service cable loop!
    add_box(parts, (0.85, 0.12, 0.65), (0.0, 5.15, 0.42), TILE_TRANSFORMER_GREY, mat)
    add_cyl(parts, 0.34, 0.34, 0.96, (0.0, 5.72, 0.48), TILE_TRANSFORMER_GREY, mat, segs=10)
    add_box(parts, (0.42, 0.54, 0.24), (0.0, 2.25, -0.26), TILE_TRANSFORMER_GREY, mat)
    # Hanging bundled Dhaka internet/cable coil ring (unmistakably Dhaka!)
    add_cyl(parts, 0.38, 0.38, 0.12, (0.0, 4.45, -0.34), TILE_IRON_GREEN, mat, segs=10, rot_deg=(90.0, 0.0, 0.0))

    obj = join_and_finalize(parts, "Dhaka_Utility_Pole", smooth=False)
    build_col("Dhaka_Utility_Pole_COL", (0.7, 9.0, 0.7), (0.0, 4.5, 0.0), mat_col)
    return obj


# ============================================================================
# 7. DHAKA BUS STOP / RICKSHAW STAND PASSENGER SHELTER
# ============================================================================
def build_bus_stop_shelter(mat, mat_col):
    parts = []
    # Raised concrete shelter platform
    add_box(parts, (5.4, 0.14, 2.1), (0.0, 0.07, 0.0), TILE_CONCRETE_POLE, mat)
    # 4 vertical steel frame stanchions + rear crossbars
    for px in (-2.4, -0.8, 0.8, 2.4):
        add_cyl(parts, 0.055, 0.055, 2.55, (px, 1.38, -0.82), TILE_IRON_GREEN, mat, segs=6)
    for px in (-2.4, 2.4):
        add_beam(parts, (px, 2.65, -0.85), (px, 2.45, 0.92), 0.05, 0.05, TILE_IRON_GREEN, mat, segs=6)

    # Curved blue corrugated passenger canopy roof
    add_box(parts, (5.6, 0.10, 1.35), (0.0, 2.72, -0.32), TILE_BUS_BLUE_ROOF, mat, rot_deg=(-8.0, 0.0, 0.0))
    add_box(parts, (5.6, 0.10, 1.10), (0.0, 2.54, 0.65), TILE_BUS_BLUE_ROOF, mat, rot_deg=(12.0, 0.0, 0.0))

    # Backlit Dhaka Route Map & Ad Lightbox Panel + Side Glass Windscreen
    add_box(parts, (2.4, 1.38, 0.12), (-0.75, 1.48, -0.76), TILE_ROUTE_BOARD, mat)
    add_box(parts, (1.5, 1.25, 0.08), (1.55, 1.45, -0.76), TILE_WHITE_STEEL, mat)

    # Slatted timber commuter bench + 2 yellow-black safety bollards at ends
    add_box(parts, (3.4, 0.08, 0.46), (0.2, 0.56, -0.28), TILE_STUMP_WOOD, mat)
    for bx in (-1.2, 0.2, 1.6):
        add_box(parts, (0.10, 0.46, 0.42), (bx, 0.32, -0.28), TILE_IRON_GREEN, mat)
    for bx in (-2.65, 2.65):
        add_cyl(parts, 0.085, 0.08, 0.88, (bx, 0.44, 0.78), TILE_CURB_BW, mat, segs=8)

    obj = join_and_finalize(parts, "Bus_Stop_Shelter", smooth=False)
    build_col("Bus_Stop_Shelter_COL", (5.5, 2.8, 2.1), (0.0, 1.4, 0.0), mat_col)
    return obj


# ============================================================================
# 8. ICONIC DHAKA HERITAGE CLOCK TOWER LANDMARK
# ============================================================================
def build_dhaka_clock_tower(mat, mat_col):
    parts = []
    # Grand stepped heritage stone plaza pedestal
    add_box(parts, (7.2, 0.38, 7.2), (0.0, 0.19, 0.0), TILE_CONCRETE_POLE, mat)
    add_box(parts, (6.0, 0.42, 6.0), (0.0, 0.59, 0.0), TILE_RED_BRICK, mat)

    # Lower arched terracotta-brick arcade base (4 corner piers + upper arch frieze)
    for px in (-1.85, 1.85):
        for pz in (-1.85, 1.85):
            add_box(parts, (1.15, 4.2, 1.15), (px, 2.90, pz), TILE_RED_BRICK, mat)
            add_box(parts, (1.32, 0.24, 1.32), (px, 5.10, pz), TILE_CREAM_PLASTER, mat)
    add_box(parts, (5.1, 1.15, 5.1), (0.0, 5.75, 0.0), TILE_RED_BRICK, mat)
    add_box(parts, (5.5, 0.26, 5.5), (0.0, 6.45, 0.0), TILE_CREAM_PLASTER, mat)

    # Mid cream-and-brick slender tower shaft with vertical corner pilasters
    add_box(parts, (3.8, 5.6, 3.8), (0.0, 9.35, 0.0), TILE_CREAM_PLASTER, mat)
    for px in (-1.92, 1.92):
        for pz in (-1.92, 1.92):
            add_box(parts, (0.42, 5.6, 0.42), (px, 9.35, pz), TILE_RED_BRICK, mat)
    add_box(parts, (4.35, 0.30, 4.35), (0.0, 12.28, 0.0), TILE_CREAM_PLASTER, mat)

    # Illuminated 4-Faced Clock Chamber (glowing golden-hour dials on N/S/E/W!)
    add_box(parts, (3.75, 3.4, 3.75), (0.0, 14.12, 0.0), TILE_RED_BRICK, mat)
    add_box(parts, (2.45, 2.45, 0.14), (0.0, 14.12, 1.92), TILE_CLOCK_DIAL, mat)
    add_box(parts, (2.45, 2.45, 0.14), (0.0, 14.12, -1.92), TILE_CLOCK_DIAL, mat)
    add_box(parts, (0.14, 2.45, 2.45), (1.92, 14.12, 0.0), TILE_CLOCK_DIAL, mat)
    add_box(parts, (0.14, 2.45, 2.45), (-1.92, 14.12, 0.0), TILE_CLOCK_DIAL, mat)

    # Crown cornice, 4 heritage corner pinnacles & ornate terracotta cupola dome with glowing finial
    add_box(parts, (4.45, 0.34, 4.45), (0.0, 15.98, 0.0), TILE_CREAM_PLASTER, mat)
    for px in (-1.85, 1.85):
        for pz in (-1.85, 1.85):
            add_cyl(parts, 0.28, 0.06, 1.45, (px, 16.85, pz), TILE_CREAM_PLASTER, mat, segs=6)
    add_cyl(parts, 1.82, 1.68, 0.90, (0.0, 16.60, 0.0), TILE_CREAM_PLASTER, mat, segs=8)
    add_cyl(parts, 1.95, 0.85, 1.35, (0.0, 17.72, 0.0), TILE_TERRACOTTA_ROOF, mat, segs=8)
    add_cyl(parts, 0.90, 0.08, 1.15, (0.0, 18.95, 0.0), TILE_TERRACOTTA_ROOF, mat, segs=8)
    add_cyl(parts, 0.14, 0.04, 0.85, (0.0, 19.90, 0.0), TILE_WARM_LAMP, mat, segs=6)

    obj = join_and_finalize(parts, "Dhaka_Clock_Tower", smooth=False)
    build_col("Dhaka_Clock_Tower_COL", (5.8, 18.0, 5.8), (0.0, 9.0, 0.0), mat_col)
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


def render_parks_preview(png_path):
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_EEVEE"
    scene.render.resolution_x = 1280
    scene.render.resolution_y = 720
    scene.render.filepath = png_path

    # Stage all 8 park & urban detail assets nicely for EEVEE visual inspection
    layout = {
        "Dhaka_Clock_Tower": (-19.0, 0.0, 4.0),
        "Park_Gazebo": (-10.0, 0.0, 3.0),
        "Football_Goalpost": (-1.0, 0.0, 3.0),
        "Cricket_Pitch_Set": (7.5, 0.0, 4.0),
        "Park_Boundary_Wall": (18.5, 0.0, 4.0),
        "Bus_Stop_Shelter": (-11.0, 0.0, -7.0),
        "Boulevard_Median_Island": (2.0, 0.0, -9.5),
        "Dhaka_Utility_Pole": (14.0, 0.0, -6.5),
    }
    for name, (sx, sy, sz) in layout.items():
        obj = bpy.data.objects.get(name)
        if obj:
            obj.location = sp(sx, sy, sz)
    for obj in bpy.data.objects:
        if obj.name.endswith("_COL"):
            obj.hide_render = True

    # Lush green park ground plane
    bpy.ops.mesh.primitive_plane_add(size=160.0, location=(0.0, 0.0, -0.02))
    gnd = bpy.context.active_object
    g_mat = bpy.data.materials.new("Park_Meadow_Preview")
    g_mat.use_nodes = True
    g_mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.18, 0.34, 0.14, 1.0)
    g_mat.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.94
    gnd.data.materials.append(g_mat)

    world = bpy.data.worlds.new("Dhaka_Golden_Sky")
    scene.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs["Color"].default_value = (0.48, 0.64, 0.84, 1.0)
    world.node_tree.nodes["Background"].inputs["Strength"].default_value = 1.05

    bpy.ops.object.light_add(type="SUN", location=(20.0, -24.0, 32.0))
    sun = bpy.context.active_object
    sun.data.energy = 3.6
    sun.data.color = (1.0, 0.92, 0.78)
    sun.rotation_euler = Euler((math.radians(44), math.radians(16), math.radians(32)), "XYZ")

    cam_pos = sp(0.5, 12.5, -27.5)
    target = sp(0.0, 4.2, 0.0)
    bpy.ops.object.camera_add(location=cam_pos)
    cam = bpy.context.active_object
    cam.data.lens = 30.0
    cam.rotation_euler = (target - cam_pos).to_track_quat("-Z", "Y").to_euler()
    scene.camera = cam

    bpy.ops.render.render(write_still=True)
    print(f"[Dhaka Blender Studio] Rendered EEVEE preview -> {png_path}")


def main():
    preview_dir = parse_cli_preview_dir()
    reset_scene()
    alb, orm, emi = generate_parks_pbr_atlas()
    mat = create_atlas_material(alb, orm, emi)
    mat_col = create_col_material()

    build_football_goalpost(mat, mat_col)
    build_cricket_pitch_set(mat)
    build_park_boundary_wall(mat, mat_col)
    build_park_gazebo(mat, mat_col)
    build_boulevard_median_island(mat)
    build_dhaka_utility_pole(mat, mat_col)
    build_bus_stop_shelter(mat, mat_col)
    build_dhaka_clock_tower(mat, mat_col)

    blend_path = os.path.join(OUT_BLEND_DIR, "dhaka_parks.blend")
    glb_path = os.path.join(OUT_MODELS_DIR, "dhaka_parks.glb")
    bpy.ops.wm.save_as_mainfile(filepath=blend_path)
    export_glb(glb_path)

    if preview_dir:
        os.makedirs(preview_dir, exist_ok=True)
        render_parks_preview(os.path.join(preview_dir, "dhaka_parks_preview.png"))


if __name__ == "__main__":
    main()
