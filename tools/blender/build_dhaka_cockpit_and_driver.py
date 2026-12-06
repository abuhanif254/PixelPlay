"""
Spielcade Engine v3.0 — Phase 2, Day 11: Blender 5.3 Visible Supercar Interior, Articulated Steering Wheel
& Seated Dhaka Driver Kit (`tools/blender/build_dhaka_cockpit_and_driver.py`)

Generates:
  1. 1024x1024 16-tile Cockpit & Character PBR Texture Atlas (`assets-raw/dhaka-horizon/textures/`):
     - `dhaka_cockpit_albedo.png`   (Alcantara charcoal, woven carbon, crimson leather stitching,
                                     brushed aluminum, glowing instrument cluster, Dhaka GPS display,
                                     urban bomber jacket, denim, skin & dark hair)
     - `dhaka_cockpit_orm.png`      (R=AO, G=Roughness, B=Metallic)
     - `dhaka_cockpit_emissive.png` (Glowing RPM gauge binnacle, infotainment Dhaka map, start button, wheel shift LEDs)
  2. Triangulated, MikkTSpace-ready glTF 2.0 pack (`assets-raw/dhaka-horizon/models/dhaka_cockpit.glb`):
     - `Car_Interior_Cockpit` (RHD Dhaka cockpit: Alcantara dash, glowing digital binnacle, center console
                               with Dhaka GPS screen, twin FIA GT racing bucket seats, pedals & rearview mirror)
     - `Steering_Wheel`       (Flat-bottom F1/GT carbon steering wheel centered at local pivot (0,0,0),
                               with crimson 12-o'clock stripe, shift paddles & glowing RPM strip)
     - `Seated_Driver_Body`   (Stylized Dhaka protagonist seated cleanly inside RHD bucket seat, max y=1.01m
                               fitting millimeter-exact beneath vx09_hypercar.glb Canopy_Glass y=1.12m!)
     - `Seated_Driver_Hands`  (Articulated driver hands gripping 9-and-3 o'clock on Steering_Wheel local pivot,
                               rotating live with steer_rad!)

Usage:
  & "C:\\Program Files\\Blender Foundation\\Blender 5.3\\blender.exe" --background --python tools/blender/build_dhaka_cockpit_and_driver.py -- --preview-dir "C:\\path\\to\\previews"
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
VX09_GLB = os.path.join(REPO_ROOT, "assets-raw", "cyber-canyon-drift", "models", "vx09_hypercar.glb")
os.makedirs(OUT_MODELS_DIR, exist_ok=True)
os.makedirs(OUT_BLEND_DIR, exist_ok=True)
os.makedirs(OUT_TEX_DIR, exist_ok=True)

# Right-Hand Drive (Authentic Dhaka / Bangladesh!) steering hub coordinates in Spielcade space
STEER_HUB_SP = (-0.35, 0.685, 0.24)
STEER_TILT_DEG = 18.0  # Tilted naturally toward seated driver

# 4x4 Cockpit & Driver PBR Atlas Tiles (tx, ty)
TILE_ALCANTARA = (0, 0)
TILE_CARBON_INTERIOR = (1, 0)
TILE_LEATHER_SEAT = (2, 0)
TILE_RED_ACCENT = (3, 0)

TILE_BRUSHED_ALUM = (0, 1)
TILE_DASH_CLUSTER = (1, 1)
TILE_GPS_SCREEN = (2, 1)
TILE_SHIFT_LEDS = (3, 1)

TILE_JACKET_NAVY = (0, 2)
TILE_SHIRT_CREAM = (1, 2)
TILE_DENIM_DARK = (2, 2)
TILE_SNEAKER_WHITE = (3, 2)

TILE_SKIN_WARM = (0, 3)
TILE_HAIR_DARK = (1, 3)
TILE_SUNGLASSES = (2, 3)
TILE_GLOVE_LEATHER = (3, 3)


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


def generate_cockpit_pbr_atlas():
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
                    n1 = hash2(lx // 2 + tx * 67, ly // 2 + ty * 109)
                    n2 = hash2(lx // 4 + tx * 41, ly // 4 + ty * 83)
                    grit = (n1 - 0.5) * 0.05 + (n2 - 0.5) * 0.04

                    r, g, b = 0.2, 0.2, 0.2
                    ao, rough, metal = 0.92, 0.72, 0.04
                    er, eg, eb = 0.0, 0.0, 0.0

                    if key == TILE_ALCANTARA:
                        r, g, b = 0.11 + grit * 0.6, 0.115 + grit * 0.6, 0.13 + grit * 0.6
                        ao, rough, metal = 0.90, 0.88, 0.0
                    elif key == TILE_CARBON_INTERIOR:
                        twill = ((lx // 4 + ly // 4) % 2) * 0.05
                        r, g, b = 0.10 + twill, 0.105 + twill, 0.12 + twill
                        ao, rough, metal = 0.92, 0.28, 0.35
                    elif key == TILE_LEATHER_SEAT:
                        # Perforated dark GT leather w/ subtle crimson accent stitch strip along edge
                        stitch = (abs(u - 0.10) < 0.025 or abs(u - 0.90) < 0.025) and ((int(v * 28.0) % 2) == 0)
                        if stitch:
                            r, g, b = 0.86, 0.12, 0.16
                            ao, rough = 0.95, 0.55
                        else:
                            perf = 0.88 if ((lx % 6 == 0) and (ly % 6 == 0)) else 1.0
                            r = (0.14 + grit * 0.5) * perf
                            g = (0.145 + grit * 0.5) * perf
                            b = (0.16 + grit * 0.5) * perf
                            ao, rough, metal = 0.90 * perf, 0.52, 0.06
                    elif key == TILE_RED_ACCENT:
                        r, g, b = 0.86 + grit * 0.3, 0.10, 0.14
                        ao, rough, metal = 0.94, 0.36, 0.12
                    elif key == TILE_BRUSHED_ALUM:
                        streak = math.sin(v * 140.0) * 0.04
                        r, g, b = 0.68 + streak, 0.71 + streak, 0.75 + streak
                        ao, rough, metal = 0.94, 0.26, 0.88
                    elif key == TILE_DASH_CLUSTER:
                        # Glowing cyan & amber Supercar Digital Tachometer + Gear Binnacle!
                        r, g, b = 0.04, 0.05, 0.07
                        ao, rough = 0.96, 0.18
                        dx = u - 0.5
                        dy = v - 0.44
                        dist = math.sqrt(dx * dx + dy * dy)
                        if 0.26 < dist < 0.34 and dy > -0.14:
                            # Sweeping cyan -> amber -> crimson RPM arc
                            if u > 0.72:
                                er, eg, eb = 1.0, 0.14, 0.22
                            elif u > 0.58:
                                er, eg, eb = 1.0, 0.64, 0.12
                            else:
                                er, eg, eb = 0.08, 0.92, 1.0
                            r, g, b = er, eg, eb
                        elif abs(u - 0.5) < 0.10 and abs(v - 0.45) < 0.10:
                            # Crisp glowing gear & digital speed readout block
                            r, g, b = 0.85, 0.96, 1.0
                            er, eg, eb = 0.75, 0.92, 1.0
                        elif 0.10 < v < 0.18 and 0.14 < u < 0.86:
                            r, g, b = 0.10, 0.82, 0.96
                            er, eg, eb = 0.08, 0.72, 0.88
                    elif key == TILE_GPS_SCREEN:
                        # Center console Dhaka Horizon GPS Navigation + 92.4 FM Radio screen!
                        border = (u < 0.05 or u > 0.95 or v < 0.06 or v > 0.94)
                        if border:
                            r, g, b = 0.08, 0.09, 0.12
                            ao, rough = 0.92, 0.28
                        else:
                            r, g, b = 0.06, 0.10, 0.16
                            er, eg, eb = 0.05, 0.10, 0.16
                            # Stylized Dhaka arterial road map grid lines + glowing green route
                            grid_x = abs(((u * 5.0) % 1.0) - 0.5) < 0.04
                            grid_y = abs(((v * 4.0) % 1.0) - 0.5) < 0.04
                            if grid_x or grid_y:
                                r, g, b = 0.18, 0.34, 0.46
                                er, eg, eb = 0.14, 0.32, 0.44
                            if abs(u - 0.48) < 0.035 and v > 0.24:
                                r, g, b = 0.22, 0.96, 0.64
                                er, eg, eb = 0.18, 0.92, 0.58
                            if v < 0.22:
                                r, g, b = 0.10, 0.20, 0.28
                                er, eg, eb = 0.08, 0.22, 0.32
                            ao, rough = 0.96, 0.16
                    elif key == TILE_SHIFT_LEDS:
                        # Steering wheel top RPM shift-light bar (emerald -> amber -> red)
                        if u < 0.38:
                            r, g, b = 0.12, 0.96, 0.42
                            er, eg, eb = 0.12, 0.96, 0.42
                        elif u < 0.70:
                            r, g, b = 1.0, 0.72, 0.10
                            er, eg, eb = 1.0, 0.72, 0.10
                        else:
                            r, g, b = 1.0, 0.14, 0.20
                            er, eg, eb = 1.0, 0.14, 0.20
                        ao, rough = 0.98, 0.15
                    elif key == TILE_JACKET_NAVY:
                        # Crisp Dhaka urban streetwear bomber jacket (deep teal-navy fabric + subtle collar trim)
                        weave = math.sin(u * 90.0) * math.sin(v * 90.0) * 0.015
                        r = 0.08 + grit * 0.4 + weave
                        g = 0.20 + grit * 0.5 + weave
                        b = 0.32 + grit * 0.6 + weave
                        ao, rough, metal = 0.92, 0.80, 0.0
                    elif key == TILE_SHIRT_CREAM:
                        r, g, b = 0.88 + grit * 0.4, 0.85 + grit * 0.4, 0.78 + grit * 0.4
                        ao, rough, metal = 0.92, 0.84, 0.0
                    elif key == TILE_DENIM_DARK:
                        tw = math.sin((u + v) * 120.0) * 0.02
                        r, g, b = 0.11 + tw, 0.15 + tw, 0.22 + tw
                        ao, rough, metal = 0.90, 0.86, 0.0
                    elif key == TILE_SNEAKER_WHITE:
                        r, g, b = 0.88, 0.89, 0.91
                        ao, rough, metal = 0.92, 0.65, 0.02
                    elif key == TILE_SKIN_WARM:
                        # Authentic warm South Asian / Bangladeshi skin tone with natural matte finish!
                        r = 0.64 + grit * 0.35
                        g = 0.44 + grit * 0.25
                        b = 0.31 + grit * 0.20
                        ao, rough, metal = 0.94, 0.70, 0.0
                    elif key == TILE_HAIR_DARK:
                        strand = math.sin(u * 130.0) * 0.02
                        r, g, b = 0.06 + strand, 0.055 + strand, 0.055 + strand
                        ao, rough, metal = 0.88, 0.62, 0.04
                    elif key == TILE_SUNGLASSES:
                        r, g, b = 0.04, 0.06, 0.09
                        ao, rough, metal = 0.96, 0.08, 0.75
                    elif key == TILE_GLOVE_LEATHER:
                        r, g, b = 0.16 + grit * 0.4, 0.14 + grit * 0.4, 0.14 + grit * 0.4
                        ao, rough, metal = 0.90, 0.56, 0.04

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

    alb_img, _ = save_img("dhaka_cockpit_albedo", albedo_px, "sRGB")
    orm_img, _ = save_img("dhaka_cockpit_orm", orm_px, "Non-Color")
    emi_img, _ = save_img("dhaka_cockpit_emissive", emissive_px, "sRGB")
    print("[Dhaka Blender Studio] Generated 1024x1024 Cockpit & Seated Driver PBR Atlas")
    return alb_img, orm_img, emi_img


def create_atlas_material(alb_img, orm_img, emi_img):
    mat = bpy.data.materials.new("Dhaka_Cockpit_Atlas_Mat")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Specular IOR Level"].default_value = 0.35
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
    bsdf.inputs["Emission Strength"].default_value = 2.0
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


def add_beam(parts, p0_sp, p1_sp, r0, r1, tile, mat, segs=10):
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


def add_sphere(parts, radius_xyz, center_xyz, tile, mat, segs=14, rings=10):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=segs, ring_count=rings, radius=1.0, location=sp(*center_xyz))
    obj = bpy.context.active_object
    rx, ry, rz = radius_xyz
    obj.scale = Vector((rx, rz, ry))
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    obj.data.materials.append(mat)
    map_box_uv_to_tile(obj, tile)
    parts.append(obj)
    return obj


def join_and_finalize(parts, name, smooth=True):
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


# ============================================================================
# 1. SUPERCAR INTERIOR COCKPIT (Fits Millimeter-Exact Inside VX-09 Canopy!)
# ============================================================================
def build_car_interior_cockpit(mat):
    parts = []
    # Cabin floor tub & rear carbon firewall bulkhead
    add_box(parts, (1.28, 0.05, 1.56), (0.0, 0.28, 0.04), TILE_ALCANTARA, mat)
    add_box(parts, (1.26, 0.64, 0.08), (0.0, 0.58, -0.72), TILE_CARBON_INTERIOR, mat)
    # Interior door trim cards (left & right lower sills below glass line y=0.79m)
    for sx in (-0.64, 0.64):
        add_box(parts, (0.06, 0.42, 1.46), (sx, 0.52, 0.04), TILE_ALCANTARA, mat)
        add_box(parts, (0.08, 0.04, 1.24), (sx * 0.95, 0.66, 0.06), TILE_RED_ACCENT, mat)

    # Sculpted Carbon Center Console Tunnel + Infotainment Dhaka GPS Screen + Push-Start Button!
    add_box(parts, (0.24, 0.22, 1.24), (0.0, 0.40, -0.02), TILE_CARBON_INTERIOR, mat)
    add_box(parts, (0.20, 0.19, 0.04), (0.0, 0.59, 0.44), TILE_CARBON_INTERIOR, mat, rot_deg=(-22.0, 0.0, 0.0))
    add_box(parts, (0.17, 0.14, 0.015), (0.0, 0.595, 0.418), TILE_GPS_SCREEN, mat, rot_deg=(-22.0, 0.0, 0.0))
    # Red anodized Engine Push-Start button + metallic gear selector toggle
    add_cyl(parts, 0.022, 0.022, 0.018, (-0.05, 0.515, 0.24), TILE_RED_ACCENT, mat, segs=10)
    add_box(parts, (0.05, 0.06, 0.08), (0.03, 0.53, 0.12), TILE_BRUSHED_ALUM, mat)

    # Sculpted Wrap-Around Alcantara Dashboard Cowling + Glowing Digital Instrument Binnacle (100% below raked windshield!)
    add_box(parts, (1.24, 0.15, 0.30), (0.0, 0.635, 0.50), TILE_ALCANTARA, mat)
    add_box(parts, (1.22, 0.038, 0.045), (0.0, 0.655, 0.35), TILE_CARBON_INTERIOR, mat)
    # Hooded Driver Gauge Binnacle directly behind the steering wheel (y_max = 0.755 at z = 0.40 -> safely inside glass!)
    add_box(parts, (0.33, 0.14, 0.18), (-0.35, 0.695, 0.42), TILE_CARBON_INTERIOR, mat)
    add_box(parts, (0.28, 0.10, 0.015), (-0.35, 0.690, 0.328), TILE_DASH_CLUSTER, mat, rot_deg=(-12.0, 0.0, 0.0))
    # Steering Column Housing reaching from dashboard to STEER_HUB_SP
    add_beam(parts, (-0.35, 0.62, 0.42), STEER_HUB_SP, 0.048, 0.038, TILE_CARBON_INTERIOR, mat, segs=10)

    # Aluminum Sport Pedals (Accelerator, Brake, Dead Pedal) in RHD footwell
    for px in (-0.48, -0.35, -0.22):
        add_box(parts, (0.06, 0.11, 0.018), (px, 0.36, 0.60), TILE_BRUSHED_ALUM, mat, rot_deg=(28.0, 0.0, 0.0))

    # Twin FIA GT Bolstered Racing Bucket Seats (Right-Hand Driver at x=-0.35 & Passenger at x=+0.35)
    for sx in (-0.35, 0.35):
        # Contoured seat cushion base + side thigh bolsters
        add_box(parts, (0.42, 0.08, 0.44), (sx, 0.34, -0.18), TILE_LEATHER_SEAT, mat, rot_deg=(-6.0, 0.0, 0.0))
        for bside in (-0.21, 0.21):
            add_box(parts, (0.07, 0.12, 0.44), (sx + bside, 0.38, -0.18), TILE_LEATHER_SEAT, mat, rot_deg=(-6.0, 0.0, 0.0))
        # Reclined GT backrest shell + side shoulder bolsters + sculpted headrest (top at y=0.92m < 1.12m roof!)
        add_box(parts, (0.40, 0.46, 0.09), (sx, 0.59, -0.44), TILE_LEATHER_SEAT, mat, rot_deg=(-22.0, 0.0, 0.0))
        add_box(parts, (0.42, 0.46, 0.03), (sx, 0.58, -0.48), TILE_CARBON_INTERIOR, mat, rot_deg=(-22.0, 0.0, 0.0))
        for bside in (-0.20, 0.20):
            add_box(parts, (0.07, 0.42, 0.14), (sx + bside, 0.60, -0.41), TILE_LEATHER_SEAT, mat, rot_deg=(-22.0, 0.0, 0.0))
        # Racing Headrest with subtle crimson top stripe
        add_box(parts, (0.24, 0.16, 0.09), (sx, 0.86, -0.54), TILE_LEATHER_SEAT, mat, rot_deg=(-14.0, 0.0, 0.0))
        add_box(parts, (0.16, 0.032, 0.095), (sx, 0.81, -0.52), TILE_RED_ACCENT, mat, rot_deg=(-14.0, 0.0, 0.0))

    # Interior Rearview Mirror suspended cleanly beneath windshield header
    add_beam(parts, (0.0, 1.00, 0.24), (0.0, 0.94, 0.22), 0.012, 0.012, TILE_CARBON_INTERIOR, mat, segs=6)
    add_box(parts, (0.20, 0.052, 0.024), (0.0, 0.93, 0.21), TILE_CARBON_INTERIOR, mat)

    return join_and_finalize(parts, "Car_Interior_Cockpit", smooth=False)


# ============================================================================
# 2. ARTICULATED FLAT-BOTTOM GT STEERING WHEEL (Centered at Local Origin 0,0,0!)
# ============================================================================
def build_steering_wheel(mat):
    """Built in local steering-wheel frame (XY wheel face, +Z toward windshield, -Z toward driver).
    Mounted at STEER_HUB_SP and rotated live around local Z by `steer_rad * 2.4`!"""
    parts = []
    radius = 0.155
    segs = 20
    ring_pts = []
    for i in range(segs):
        a = (i / float(segs)) * math.tau
        px = math.cos(a) * radius
        py = math.sin(a) * radius
        # Authentic flat-bottom GT race rim!
        if py < -radius * 0.72:
            py = -radius * 0.72
        ring_pts.append((px, py, 0.0))

    for i in range(segs):
        p0 = ring_pts[i]
        p1 = ring_pts[(i + 1) % segs]
        # Crimson 12-o'clock top centering marker!
        is_top = (p0[1] > radius * 0.90 and abs(p0[0]) < 0.035)
        tile = TILE_RED_ACCENT if is_top else TILE_LEATHER_SEAT
        add_beam(parts, p0, p1, 0.019, 0.019, tile, mat, segs=8)

    # Central carbon airbag hub + glowing LED RPM shift-light strip at 12 o'clock + 3 brushed alloy spokes
    add_cyl(parts, 0.058, 0.052, 0.052, (0.0, 0.0, 0.01), TILE_CARBON_INTERIOR, mat, segs=12, rot_deg=(90.0, 0.0, 0.0))
    add_box(parts, (0.075, 0.018, 0.016), (0.0, 0.044, -0.018), TILE_SHIFT_LEDS, mat)
    # Left, Right & Bottom spokes
    add_box(parts, (0.125, 0.030, 0.018), (-0.088, -0.005, 0.004), TILE_BRUSHED_ALUM, mat)
    add_box(parts, (0.125, 0.030, 0.018), (0.088, -0.005, 0.004), TILE_BRUSHED_ALUM, mat)
    add_box(parts, (0.034, 0.095, 0.018), (0.0, -0.068, 0.004), TILE_BRUSHED_ALUM, mat)
    # Dual aluminum paddle shifters behind wheel spokes
    for side in (-1.0, 1.0):
        add_box(parts, (0.034, 0.092, 0.008), (side * 0.088, 0.018, 0.034), TILE_BRUSHED_ALUM, mat)

    return join_and_finalize(parts, "Steering_Wheel", smooth=True)


# ============================================================================
# 3. SEATED DHAKA DRIVER BODY (Visible Through Canopy Glass; Max Y = 1.02m!)
# ============================================================================
def build_seated_driver_body(mat):
    parts = []
    sx = STEER_HUB_SP[0]  # -0.35m (authentic Dhaka Right-Hand Drive!)

    # Seated Thighs, Bent Knees & Lower Legs reaching onto the pedals
    for side in (-0.11, 0.11):
        add_beam(parts, (sx + side, 0.40, -0.24), (sx + side, 0.45, 0.10), 0.084, 0.070, TILE_DENIM_DARK, mat, segs=10)
        add_beam(parts, (sx + side, 0.45, 0.10), (sx + side * 0.85, 0.35, 0.50), 0.064, 0.050, TILE_DENIM_DARK, mat, segs=10)
        add_box(parts, (0.088, 0.058, 0.18), (sx + side * 0.85, 0.33, 0.56), TILE_SNEAKER_WHITE, mat, rot_deg=(24.0, 0.0, 0.0))

    # Pelvis & Reclined Urban Bomber Jacket Torso + Cream T-Shirt Chest + Jacket Collar
    add_box(parts, (0.31, 0.12, 0.24), (sx, 0.42, -0.26), TILE_DENIM_DARK, mat)
    add_box(parts, (0.35, 0.33, 0.18), (sx, 0.62, -0.32), TILE_JACKET_NAVY, mat, rot_deg=(-18.0, 0.0, 0.0))
    add_box(parts, (0.14, 0.28, 0.05), (sx, 0.63, -0.23), TILE_SHIRT_CREAM, mat, rot_deg=(-18.0, 0.0, 0.0))
    # Sculpted rounded shoulders + upper arms angled naturally toward steering wheel elbows
    for side in (-0.195, 0.195):
        add_sphere(parts, (0.076, 0.072, 0.080), (sx + side, 0.74, -0.33), TILE_JACKET_NAVY, mat, segs=10, rings=8)
        add_beam(parts, (sx + side, 0.73, -0.32), (sx + side * 1.02, 0.64, -0.05), 0.060, 0.050, TILE_JACKET_NAVY, mat, segs=10)
        add_sphere(parts, (0.048, 0.048, 0.048), (sx + side * 1.02, 0.64, -0.05), TILE_JACKET_NAVY, mat, segs=8, rings=6)

    # Neck, Stylized Contoured Head, Dark Dhaka Hair & Sleek Aviator Sunglasses (Head top = 0.99m < 1.12m roof!)
    add_cyl(parts, 0.050, 0.046, 0.090, (sx, 0.805, -0.34), TILE_SKIN_WARM, mat, segs=10)
    add_sphere(parts, (0.086, 0.098, 0.095), (sx, 0.885, -0.33), TILE_SKIN_WARM, mat, segs=14, rings=10)
    # Stylized Swept Dark Hair Crown + Back Volume
    add_sphere(parts, (0.092, 0.070, 0.102), (sx, 0.928, -0.345), TILE_HAIR_DARK, mat, segs=12, rings=8)
    add_box(parts, (0.165, 0.062, 0.085), (sx, 0.89, -0.39), TILE_HAIR_DARK, mat)
    # Aviator Sunglasses
    add_box(parts, (0.062, 0.030, 0.018), (sx - 0.037, 0.895, -0.238), TILE_SUNGLASSES, mat)
    add_box(parts, (0.062, 0.030, 0.018), (sx + 0.037, 0.895, -0.238), TILE_SUNGLASSES, mat)
    add_box(parts, (0.030, 0.010, 0.014), (sx, 0.902, -0.238), TILE_BRUSHED_ALUM, mat)

    return join_and_finalize(parts, "Seated_Driver_Body", smooth=True)


# ============================================================================
# 4. ARTICULATED DRIVER HANDS & FOREARMS (Mounted on Steering Wheel Pivot!)
# ============================================================================
def build_seated_driver_hands(mat):
    """Built in local Steering_Wheel frame so both gloved/warm hands grip 9-and-3 o'clock
    and rotate seamlessly with the wheel as you turn left/right!"""
    parts = []
    radius = 0.155
    for side in (-1.0, 1.0):
        gx = side * radius
        # Contoured gripping palm + wrapped fingers at 9 & 3 o'clock on wheel rim
        add_sphere(parts, (0.034, 0.044, 0.038), (gx, 0.005, -0.012), TILE_SKIN_WARM, mat, segs=10, rings=8)
        add_box(parts, (0.040, 0.056, 0.034), (gx * 0.95, 0.005, 0.008), TILE_GLOVE_LEATHER, mat)
        # Wrist & jacket cuff extending cleanly back toward the driver's elbows (-Z)
        add_beam(parts, (gx, -0.005, -0.030), (gx * 1.15, -0.045, -0.24), 0.036, 0.046, TILE_JACKET_NAVY, mat, segs=10)

    return join_and_finalize(parts, "Seated_Driver_Hands", smooth=True)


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


def render_cockpit_preview(png_path):
    """Imports real vx09_hypercar.glb around our cockpit & seated driver so we visually verify
    100% millimeter-accurate fit & clear visibility through the translucent Canopy_Glass in EEVEE!"""
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_EEVEE"
    scene.render.resolution_x = 1280
    scene.render.resolution_y = 720
    scene.render.filepath = png_path

    # Position articulated Steering_Wheel & Seated_Driver_Hands onto the steering column hub for preview
    sw = bpy.data.objects.get("Steering_Wheel")
    sh = bpy.data.objects.get("Seated_Driver_Hands")
    tilt_rad = math.radians(STEER_TILT_DEG)
    for obj in (sw, sh):
        if obj:
            obj.location = sp(*STEER_HUB_SP)
            obj.rotation_euler = Euler((tilt_rad, math.radians(-18.0), 0.0), "XYZ")

    # Import vx09_hypercar.glb to inspect exact fit inside the real supercar body!
    if os.path.exists(VX09_GLB):
        bpy.ops.import_scene.gltf(filepath=VX09_GLB)
        glass = bpy.data.objects.get("Canopy_Glass")
        if glass:
            # Make Canopy_Glass crystal-clear Fresnel tinted glass matching Renderer v3.0 alpha_glass_pipeline!
            gmat = bpy.data.materials.new("Preview_Alpha_Glass")
            gmat.use_nodes = True
            bsdf = gmat.node_tree.nodes["Principled BSDF"]
            bsdf.inputs["Base Color"].default_value = (0.58, 0.78, 0.92, 1.0)
            bsdf.inputs["Roughness"].default_value = 0.05
            bsdf.inputs["Alpha"].default_value = 0.20
            glass.data.materials.clear()
            glass.data.materials.append(gmat)
        for col_name in ("Chassis_COL", "Tire", "Rim", "Brake_Disc", "Active_Wing"):
            o = bpy.data.objects.get(col_name)
            if o and col_name == "Chassis_COL":
                o.hide_render = True

    world = bpy.data.worlds.new("Cockpit_Studio")
    scene.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs["Color"].default_value = (0.14, 0.18, 0.24, 1.0)
    world.node_tree.nodes["Background"].inputs["Strength"].default_value = 1.25

    bpy.ops.object.light_add(type="SUN", location=(4.0, -5.0, 8.0))
    sun = bpy.context.active_object
    sun.data.energy = 3.2
    sun.rotation_euler = Euler((math.radians(48), math.radians(15), math.radians(35)), "XYZ")

    # Warm cabin accent light so interior stitching, dashboard & driver are clearly visible in audit!
    bpy.ops.object.light_add(type="POINT", location=sp(0.0, 1.02, 0.15))
    cabin_l = bpy.context.active_object
    cabin_l.data.energy = 28.0
    cabin_l.data.color = (1.0, 0.94, 0.85)

    # 3/4 Front-Right Hero Camera looking straight through the windshield at the seated driver & wheel!
    cam_pos = sp(-1.85, 1.48, 1.65)
    target = sp(-0.22, 0.76, -0.08)
    bpy.ops.object.camera_add(location=cam_pos)
    cam = bpy.context.active_object
    cam.data.lens = 42.0
    cam.rotation_euler = (target - cam_pos).to_track_quat("-Z", "Y").to_euler()
    scene.camera = cam

    bpy.ops.render.render(write_still=True)
    print(f"[Dhaka Blender Studio] Rendered Cockpit & Seated Driver EEVEE preview -> {png_path}")


def main():
    preview_dir = parse_cli_preview_dir()
    reset_scene()
    alb, orm, emi = generate_cockpit_pbr_atlas()
    mat = create_atlas_material(alb, orm, emi)

    build_car_interior_cockpit(mat)
    build_steering_wheel(mat)
    build_seated_driver_body(mat)
    build_seated_driver_hands(mat)

    blend_path = os.path.join(OUT_BLEND_DIR, "dhaka_cockpit.blend")
    glb_path = os.path.join(OUT_MODELS_DIR, "dhaka_cockpit.glb")
    bpy.ops.wm.save_as_mainfile(filepath=blend_path)
    export_glb(glb_path)

    if preview_dir:
        os.makedirs(preview_dir, exist_ok=True)
        render_cockpit_preview(os.path.join(preview_dir, "dhaka_cockpit_preview.png"))


if __name__ == "__main__":
    main()
