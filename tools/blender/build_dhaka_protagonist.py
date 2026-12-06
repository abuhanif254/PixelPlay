"""
Spielcade Engine v3.0 — Phase 2, Day 13: Blender 5.3 Articulated Third-Person Dhaka Protagonist
(`tools/blender/build_dhaka_protagonist.py`)

Generates:
  Triangulated, MikkTSpace-ready glTF 2.0 articulated character pack
  (`assets-raw/dhaka-horizon/models/dhaka_protagonist.glb`) sharing the verified
  1024px `dhaka_cockpit` PBR atlas (`0 KB` extra VRAM / 100% visual continuity
  with the seated VX-09 supercar driver!):
    - `Player_Torso_Head` (Local pivot at hip/waist y=0.88m: bomber jacket w/ crimson
                           trim, cream tee, crossbody leather sling pack, contoured head,
                           swept dark Dhaka hair & brushed-aluminum aviator sunglasses)
    - `Player_Arm_L`      (Local pivot at left shoulder (+0.235, 1.40, -0.01), smartwatch on wrist)
    - `Player_Arm_R`      (Local pivot at right shoulder (-0.235, 1.40, -0.01))
    - `Player_Leg_L`      (Local pivot at left hip (+0.11, 0.88, 0.0), sole grounded at y=-0.88m)
    - `Player_Leg_R`      (Local pivot at right hip (-0.11, 0.88, 0.0), sole grounded at y=-0.88m)
    - `Player_Capsule_COL`(Collision reference capsule volume 0.66m x 1.76m x 0.66m)

Usage:
  & "C:\\Program Files\\Blender Foundation\\Blender 5.3\\blender.exe" --background --python tools/blender/build_dhaka_protagonist.py -- --preview-dir "C:\\path\\to\\previews"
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
TEX_DIR = os.path.join(REPO_ROOT, "assets-raw", "dhaka-horizon", "textures")
os.makedirs(OUT_MODELS_DIR, exist_ok=True)
os.makedirs(OUT_BLEND_DIR, exist_ok=True)

# Exact Joint Pivots in Spielcade World Space (Soles = 0.000m, Standing Crown = 1.77m)
HIP_PIVOT_Y = 0.88
HIP_OFFSET_X = 0.108
SHOULDER_PIVOT_Y = 1.365
SHOULDER_OFFSET_X = 0.208
SHOULDER_OFFSET_Z = -0.012

# 4x4 `dhaka_cockpit` PBR Atlas Tiles (shared with Seated_Driver_Body for 100% identity match!)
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
    """Spielcade (+X left, +Y up, +Z forward) -> Blender (+X, -Z, +Y)."""
    return Vector((sx, -sz, sy))


def sp_size(wx, hy, lz):
    return Vector((wx, lz, hy))


def clamp01(v):
    return 0.0 if v < 0.0 else (1.0 if v > 1.0 else v)


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    bpy.context.scene.unit_settings.scale_length = 1.0


def load_shared_atlas_material():
    alb_path = os.path.join(TEX_DIR, "dhaka_cockpit_albedo.png")
    orm_path = os.path.join(TEX_DIR, "dhaka_cockpit_orm.png")
    emi_path = os.path.join(TEX_DIR, "dhaka_cockpit_emissive.png")
    for p in (alb_path, orm_path, emi_path):
        if not os.path.exists(p):
            raise FileNotFoundError(
                f"Missing shared character atlas texture: {p}. Run build_dhaka_cockpit_and_driver.py first."
            )

    alb_img = bpy.data.images.load(alb_path)
    alb_img.colorspace_settings.name = "sRGB"
    orm_img = bpy.data.images.load(orm_path)
    orm_img.colorspace_settings.name = "Non-Color"
    emi_img = bpy.data.images.load(emi_path)
    emi_img.colorspace_settings.name = "sRGB"

    mat = bpy.data.materials.new("Dhaka_Protagonist_Atlas_Mat")
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Specular IOR Level"].default_value = 0.32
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
    bsdf.inputs["Emission Strength"].default_value = 1.6
    return mat


def map_box_uv_to_tile(obj, tile):
    mesh = obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    uv_layer = bm.loops.layers.uv.verify()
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
    if bevel > 0.0:
        mod = obj.modifiers.new("Bevel", "BEVEL")
        mod.width = bevel
        mod.segments = 2
        bpy.ops.object.modifier_apply(modifier=mod.name)
    obj.data.materials.append(mat)
    map_box_uv_to_tile(obj, tile)
    parts.append(obj)
    return obj


def add_cyl(parts, r_bot, r_top, height, center_xyz, tile, mat, segs=14, rot_deg=(0.0, 0.0, 0.0), scale_xz=(1.0, 1.0)):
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


def add_beam(parts, p0_sp, p1_sp, r0, r1, tile, mat, segs=12):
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


def add_sphere(parts, radius_xyz, center_xyz, tile, mat, segs=16, rings=12, rot_deg=(0.0, 0.0, 0.0)):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=segs, ring_count=rings, radius=1.0, location=sp(*center_xyz))
    obj = bpy.context.active_object
    rx, ry, rz = radius_xyz
    obj.scale = Vector((rx, rz, ry))
    if any(abs(a) > 1e-4 for a in rot_deg):
        ax, ay, az = rot_deg
        obj.rotation_euler = Euler((math.radians(ax), math.radians(-az), math.radians(ay)), "XYZ")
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


# ============================================================================
# 1. TORSO, HEAD, BOMBER JACKET & CROSSBODY SLING (Local Pivot = Hip y=0.88m!)
# ============================================================================
def build_player_torso_head(mat):
    """Built around local waist/hip origin (0, 0, 0) == world y=0.88m so sprint lean
    and subtle walk torso twist pivot naturally above the hips."""
    parts = []

    # Pelvis / Denim Waistband + Leather Belt & Brushed Metal Buckle
    add_cyl(parts, 0.162, 0.168, 0.13, (0.0, 0.015, 0.0), TILE_DENIM_DARK, mat, segs=16, scale_xz=(1.12, 0.78))
    add_cyl(parts, 0.166, 0.166, 0.036, (0.0, 0.072, 0.0), TILE_GLOVE_LEATHER, mat, segs=16, scale_xz=(1.13, 0.80))
    add_box(parts, (0.058, 0.042, 0.022), (0.0, 0.072, 0.134), TILE_BRUSHED_ALUM, mat, bevel=0.004)

    # Cream Streetwear T-Shirt Inner Torso & Hem peeking subtly above belt
    add_cyl(parts, 0.145, 0.165, 0.44, (0.0, 0.305, 0.018), TILE_SHIRT_CREAM, mat, segs=16, scale_xz=(1.02, 0.72))

    # Tailored Deep Teal-Navy Dhaka Urban Bomber Jacket (Athletic V-Taper + Natural Sloped Shoulders!)
    add_cyl(parts, 0.162, 0.166, 0.052, (0.0, 0.122, -0.008), TILE_ALCANTARA, mat, segs=16, scale_xz=(1.10, 0.76))
    # Main back + side bomber shell
    add_cyl(parts, 0.160, 0.196, 0.38, (0.0, 0.325, -0.020), TILE_JACKET_NAVY, mat, segs=18, scale_xz=(1.06, 0.72))
    # Left & Right tailored bomber front panels framing a sleek 9cm cream tee stripe + crisp crimson zipper piping
    for side in (-1.0, 1.0):
        add_box(
            parts,
            (0.146, 0.37, 0.115),
            (side * 0.098, 0.325, 0.058),
            TILE_JACKET_NAVY,
            mat,
            rot_deg=(0.0, side * -14.0, 0.0),
            bevel=0.024,
        )
        # Crimson vertical bomber zipper edge proud of the jacket lapel
        add_box(
            parts,
            (0.014, 0.365, 0.020),
            (side * 0.036, 0.325, 0.118),
            TILE_RED_ACCENT,
            mat,
            bevel=0.003,
        )
        # Natural anatomical trapezius slope from collar base smoothly down into the shoulder sockets!
        add_beam(
            parts,
            (side * 0.068, 0.535, -0.012),
            (side * 0.195, 0.482, -0.012),
            0.066,
            0.062,
            TILE_JACKET_NAVY,
            mat,
            segs=12,
        )

    # Ribbed Stand-Up Bomber Collar around back & sides of neck
    add_cyl(parts, 0.090, 0.094, 0.062, (0.0, 0.548, -0.018), TILE_ALCANTARA, mat, segs=14, scale_xz=(1.04, 0.92))

    # Stylish Dhaka Urban Crossbody Sling Bag (Clean flat chest strap + compact matte-leather pack on back!)
    add_box(
        parts,
        (0.044, 0.43, 0.018),
        (-0.005, 0.34, 0.130),
        TILE_GLOVE_LEATHER,
        mat,
        rot_deg=(2.0, 0.0, -34.0),
        bevel=0.004,
    )
    add_box(parts, (0.052, 0.038, 0.022), (0.052, 0.415, 0.136), TILE_BRUSHED_ALUM, mat, rot_deg=(2.0, 0.0, -34.0), bevel=0.004)
    # Shoulder wrap over left trapezius & waist wrap around right rib connecting seamlessly to back pack
    add_beam(parts, (0.112, 0.518, 0.118), (0.112, 0.525, -0.105), 0.020, 0.020, TILE_GLOVE_LEATHER, mat, segs=8)
    add_beam(parts, (-0.125, 0.175, 0.110), (-0.135, 0.185, -0.125), 0.020, 0.020, TILE_GLOVE_LEATHER, mat, segs=8)
    # Compact slanted tech sling pack resting cleanly on upper back (visible from 3rd-person follow cam!)
    add_box(parts, (0.20, 0.26, 0.082), (-0.01, 0.33, -0.162), TILE_LEATHER_SEAT, mat, rot_deg=(4.0, 0.0, -14.0), bevel=0.022)
    add_box(parts, (0.15, 0.022, 0.018), (-0.01, 0.39, -0.204), TILE_RED_ACCENT, mat, rot_deg=(4.0, 0.0, -14.0), bevel=0.004)

    # Sculpted Warm-Skin Neck
    add_cyl(parts, 0.056, 0.048, 0.11, (0.0, 0.605, 0.002), TILE_SKIN_WARM, mat, segs=12)

    # Stylized Contoured Head (Warm Bangladeshi skin tone, sculpted jawline, ears & nose bridge!)
    add_sphere(parts, (0.092, 0.112, 0.104), (0.0, 0.725, 0.010), TILE_SKIN_WARM, mat, segs=18, rings=14)
    # Defined chin / jaw taper
    add_sphere(parts, (0.068, 0.064, 0.072), (0.0, 0.665, 0.030), TILE_SKIN_WARM, mat, segs=12, rings=8)
    # Subtle sculpted nose bridge & ears
    add_box(parts, (0.024, 0.040, 0.032), (0.0, 0.715, 0.110), TILE_SKIN_WARM, mat, rot_deg=(-12.0, 0.0, 0.0), bevel=0.008)
    for side in (-1.0, 1.0):
        add_sphere(parts, (0.018, 0.032, 0.024), (side * 0.093, 0.720, 0.004), TILE_SKIN_WARM, mat, segs=8, rings=6)

    # Modern Dhaka Swept Dark Hair (Layered top volume + clean side taper + back fade -> crown at y=0.89m -> 1.77m!)
    add_sphere(parts, (0.099, 0.076, 0.112), (0.0, 0.788, -0.004), TILE_HAIR_DARK, mat, segs=16, rings=10)
    add_sphere(parts, (0.088, 0.052, 0.096), (0.012, 0.824, 0.024), TILE_HAIR_DARK, mat, segs=14, rings=8, rot_deg=(-10.0, 0.0, -8.0))
    add_sphere(parts, (0.094, 0.082, 0.082), (0.0, 0.742, -0.046), TILE_HAIR_DARK, mat, segs=14, rings=8)

    # Brushed-Aluminum Aviator Sunglasses
    for side in (-1.0, 1.0):
        add_box(parts, (0.058, 0.034, 0.016), (side * 0.039, 0.735, 0.105), TILE_SUNGLASSES, mat, bevel=0.005)
        add_beam(parts, (side * 0.068, 0.742, 0.100), (side * 0.092, 0.738, 0.006), 0.005, 0.005, TILE_BRUSHED_ALUM, mat, segs=6)
    add_box(parts, (0.032, 0.010, 0.014), (0.0, 0.744, 0.106), TILE_BRUSHED_ALUM, mat)

    return join_and_finalize(parts, "Player_Torso_Head", smooth=True)


# ============================================================================
# 2. ARTICULATED ARMS (Local Pivot = Shoulder Joint (0, 0, 0)!)
# ============================================================================
def build_player_arm(mat, side_sign, name, with_watch=False):
    """`side_sign = +1.0` for LEFT arm (`+X`), `-1.0` for RIGHT arm (`-X`).
    Local origin (0,0,0) sits inside the shoulder socket so swing rotations stay seamless!"""
    parts = []
    # Sleek human deltoid shoulder cap blending naturally from trapezius (no football-pad bulge!)
    add_sphere(parts, (0.062, 0.060, 0.064), (0.0, 0.0, 0.0), TILE_JACKET_NAVY, mat, segs=12, rings=8)
    # Upper arm bomber sleeve
    add_beam(parts, (0.0, -0.01, 0.0), (side_sign * 0.020, -0.255, -0.015), 0.058, 0.050, TILE_JACKET_NAVY, mat, segs=12)
    # Rounded elbow joint
    add_sphere(parts, (0.049, 0.049, 0.049), (side_sign * 0.020, -0.255, -0.015), TILE_JACKET_NAVY, mat, segs=10, rings=8)
    # Slightly forward-bent athletic forearm sleeve + ribbed cuff
    add_beam(parts, (side_sign * 0.020, -0.255, -0.015), (side_sign * 0.022, -0.475, 0.042), 0.048, 0.040, TILE_JACKET_NAVY, mat, segs=12)
    add_cyl(parts, 0.042, 0.042, 0.036, (side_sign * 0.022, -0.468, 0.038), TILE_ALCANTARA, mat, segs=12, rot_deg=(12.0, 0.0, 0.0))

    # Wrist + optional glowing cyan Dhaka smartwatch on left wrist!
    add_beam(parts, (side_sign * 0.022, -0.475, 0.042), (side_sign * 0.020, -0.525, 0.054), 0.034, 0.031, TILE_SKIN_WARM, mat, segs=10)
    if with_watch:
        add_cyl(parts, 0.039, 0.039, 0.024, (side_sign * 0.022, -0.502, 0.048), TILE_CARBON_INTERIOR, mat, segs=10, rot_deg=(12.0, 0.0, 0.0))
        add_box(parts, (0.014, 0.028, 0.026), (side_sign * 0.056, -0.502, 0.052), TILE_GPS_SCREEN, mat, bevel=0.003)

    # Contoured Palm, Curled Fingers & Thumb
    add_box(parts, (0.040, 0.068, 0.064), (side_sign * 0.018, -0.558, 0.058), TILE_SKIN_WARM, mat, rot_deg=(8.0, 0.0, 0.0), bevel=0.012)
    add_box(parts, (0.032, 0.042, 0.048), (side_sign * 0.013, -0.602, 0.052), TILE_SKIN_WARM, mat, rot_deg=(-12.0, 0.0, 0.0), bevel=0.009)
    add_beam(parts, (side_sign * 0.002, -0.542, 0.076), (side_sign * -0.014, -0.580, 0.092), 0.014, 0.011, TILE_SKIN_WARM, mat, segs=8)

    return join_and_finalize(parts, name, smooth=True)


# ============================================================================
# 3. ARTICULATED LEGS & STREETWEAR SNEAKERS (Local Pivot = Hip y=0, Sole y=-0.88!)
# ============================================================================
def build_player_leg(mat, side_sign, name):
    """Local origin (0,0,0) = hip joint at world y=0.88m.
    Sneaker sole rests cleanly at local y=-0.880m (world y=0.000m!)."""
    parts = []
    # Hip joint sphere preventing any seam gap during full-stride sprinting
    add_sphere(parts, (0.092, 0.092, 0.094), (0.0, 0.0, 0.0), TILE_DENIM_DARK, mat, segs=14, rings=10)
    # Tapered dark denim thigh
    add_beam(parts, (0.0, 0.0, 0.0), (0.0, -0.405, 0.018), 0.090, 0.072, TILE_DENIM_DARK, mat, segs=14)
    # Sculpted knee joint
    add_sphere(parts, (0.071, 0.070, 0.072), (0.0, -0.405, 0.018), TILE_DENIM_DARK, mat, segs=12, rings=8)
    # Tapered slim denim jogger calf
    add_beam(parts, (0.0, -0.405, 0.018), (0.0, -0.770, -0.012), 0.068, 0.052, TILE_DENIM_DARK, mat, segs=14)
    # Ribbed ankle cuff
    add_cyl(parts, 0.054, 0.054, 0.032, (0.0, -0.772, -0.012), TILE_ALCANTARA, mat, segs=12)

    # Detailed White & Crimson Streetwear Low-Top Sneaker (Sole bottom = EXACT local y = -0.880m!)
    # Thick cushioned white rubber outsole (y = -0.880..-0.842)
    add_box(parts, (0.112, 0.038, 0.268), (0.0, -0.861, 0.048), TILE_SNEAKER_WHITE, mat, bevel=0.008)
    # Crimson heel stabilizer accent stripe
    add_box(parts, (0.116, 0.022, 0.110), (0.0, -0.838, -0.028), TILE_RED_ACCENT, mat, bevel=0.004)
    # Sneaker upper vamp & padded ankle collar
    add_box(parts, (0.104, 0.068, 0.185), (0.0, -0.816, 0.022), TILE_SNEAKER_WHITE, mat, bevel=0.018)
    # Rounded sneaker toe cap
    add_sphere(parts, (0.053, 0.034, 0.072), (0.0, -0.832, 0.118), TILE_SNEAKER_WHITE, mat, segs=12, rings=8)
    # Dark tongue / lace block
    add_box(parts, (0.066, 0.028, 0.088), (0.0, -0.790, 0.065), TILE_ALCANTARA, mat, rot_deg=(18.0, 0.0, 0.0), bevel=0.006)

    return join_and_finalize(parts, name, smooth=True)


def build_player_capsule_collider(mat):
    """Exports `Player_Capsule_COL` (`0.66m x 1.76m x 0.66m` grounded at y=0..1.76m)
    matching Rapier3D `Capsule::new_y(0.55, 0.33)`!"""
    parts = []
    add_cyl(parts, 0.33, 0.33, 1.76, (0.0, 0.88, 0.0), TILE_ALCANTARA, mat, segs=12)
    return join_and_finalize(parts, "Player_Capsule_COL", smooth=False)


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


def duplicate_assembled_character(offset_x, yaw_deg, stride_rad, lean_deg):
    """Creates a posed studio showcase instance from the exported 5 articulated parts."""
    torso = bpy.data.objects["Player_Torso_Head"]
    arm_l = bpy.data.objects["Player_Arm_L"]
    arm_r = bpy.data.objects["Player_Arm_R"]
    leg_l = bpy.data.objects["Player_Leg_L"]
    leg_r = bpy.data.objects["Player_Leg_R"]

    root = bpy.data.objects.new(f"Showcase_{offset_x}", None)
    bpy.context.scene.collection.objects.link(root)
    root.location = sp(offset_x, 0.0, 0.0)
    root.rotation_euler = Euler((0.0, 0.0, math.radians(yaw_deg)), "XYZ")

    def spawn_part(src, local_sp, pitch_rad=0.0, roll_rad=0.0):
        dup = src.copy()
        dup.data = src.data
        dup.hide_render = False
        dup.hide_viewport = False
        bpy.context.scene.collection.objects.link(dup)
        dup.parent = root
        dup.location = sp(*local_sp)
        # Pitch forward (+X rotation in Spielcade/Blender tilts top toward +Z / -Y_blender)
        dup.rotation_euler = Euler((pitch_rad, roll_rad, 0.0), "XYZ")
        return dup

    lean_rad = math.radians(lean_deg)
    # Note: In Blender (+X right-ish, -Y forward, +Z up), rotating +X tilts +Z toward -Y (forward!)
    spawn_part(torso, (0.0, HIP_PIVOT_Y, 0.0), pitch_rad=lean_rad)
    # Shoulder offset shifts slightly forward with torso lean
    sh_z = SHOULDER_OFFSET_Z + math.sin(lean_rad) * (SHOULDER_PIVOT_Y - HIP_PIVOT_Y)
    sh_y = HIP_PIVOT_Y + math.cos(lean_rad) * (SHOULDER_PIVOT_Y - HIP_PIVOT_Y)
    spawn_part(arm_l, (SHOULDER_OFFSET_X, sh_y, sh_z), pitch_rad=-stride_rad * 0.85, roll_rad=math.radians(4.0))
    spawn_part(arm_r, (-SHOULDER_OFFSET_X, sh_y, sh_z), pitch_rad=stride_rad * 0.85, roll_rad=math.radians(-4.0))
    spawn_part(leg_l, (HIP_OFFSET_X, HIP_PIVOT_Y, 0.0), pitch_rad=stride_rad)
    spawn_part(leg_r, (-HIP_OFFSET_X, HIP_PIVOT_Y, 0.0), pitch_rad=-stride_rad)


def render_protagonist_preview(png_path):
    """Renders a 3-pose EEVEE visual audit (Front 3/4 Hero | Mid-Sprint Stride | Back 3/4 Follow Cam)
    standing on a Dhaka footpath slab so proportions, joints, sling pack & sole grounding are verified!"""
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_EEVEE"
    scene.render.resolution_x = 1280
    scene.render.resolution_y = 720
    scene.render.filepath = png_path

    # Hide origin-stacked source parts & collider during showcase render
    for name in (
        "Player_Torso_Head",
        "Player_Arm_L",
        "Player_Arm_R",
        "Player_Leg_L",
        "Player_Leg_R",
        "Player_Capsule_COL",
    ):
        obj = bpy.data.objects.get(name)
        if obj:
            obj.hide_render = True

    # Pose 1 (Left): Front 3/4 Hero Standing Pose
    duplicate_assembled_character(-1.05, yaw_deg=26.0, stride_rad=0.06, lean_deg=0.0)
    # Pose 2 (Center): Dynamic Mid-Sprint Stride Pose (verifies zero hip/shoulder seams!)
    duplicate_assembled_character(0.0, yaw_deg=-52.0, stride_rad=0.72, lean_deg=11.0)
    # Pose 3 (Right): Back 3/4 Third-Person Gameplay View (crossbody pack, jacket back & fade)
    duplicate_assembled_character(1.05, yaw_deg=155.0, stride_rad=-0.22, lean_deg=4.0)

    # Dhaka footpath studio floor plane at y = 0.000m (checks exact sneaker sole grounding!)
    bpy.ops.mesh.primitive_plane_add(size=12.0, location=sp(0.0, 0.0, 0.0))
    floor = bpy.context.active_object
    fmat = bpy.data.materials.new("Studio_Footpath")
    fmat.use_nodes = True
    fmat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.32, 0.34, 0.37, 1.0)
    fmat.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.85
    floor.data.materials.append(fmat)

    world = bpy.data.worlds.new("Protagonist_Studio")
    scene.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs["Color"].default_value = (0.14, 0.19, 0.26, 1.0)
    world.node_tree.nodes["Background"].inputs["Strength"].default_value = 1.15

    bpy.ops.object.light_add(type="SUN", location=(3.0, -5.0, 6.0))
    sun = bpy.context.active_object
    sun.data.energy = 3.6
    sun.rotation_euler = Euler((math.radians(44), math.radians(12), math.radians(28)), "XYZ")

    bpy.ops.object.light_add(type="POINT", location=sp(-2.4, 2.2, 3.2))
    fill = bpy.context.active_object
    fill.data.energy = 120.0
    fill.data.color = (1.0, 0.92, 0.82)

    cam_pos = sp(0.0, 1.12, 4.45)
    target = sp(0.0, 0.90, 0.0)
    bpy.ops.object.camera_add(location=cam_pos)
    cam = bpy.context.active_object
    cam.data.lens = 45.0
    cam.rotation_euler = (target - cam_pos).to_track_quat("-Z", "Y").to_euler()
    scene.camera = cam

    bpy.ops.render.render(write_still=True)
    print(f"[Dhaka Blender Studio] Rendered Protagonist 3-Pose EEVEE preview -> {png_path}")


def main():
    preview_dir = parse_cli_preview_dir()
    reset_scene()
    mat = load_shared_atlas_material()

    build_player_torso_head(mat)
    build_player_arm(mat, 1.0, "Player_Arm_L", with_watch=True)
    build_player_arm(mat, -1.0, "Player_Arm_R", with_watch=False)
    build_player_leg(mat, 1.0, "Player_Leg_L")
    build_player_leg(mat, -1.0, "Player_Leg_R")
    build_player_capsule_collider(mat)

    blend_path = os.path.join(OUT_BLEND_DIR, "dhaka_protagonist.blend")
    glb_path = os.path.join(OUT_MODELS_DIR, "dhaka_protagonist.glb")
    bpy.ops.wm.save_as_mainfile(filepath=blend_path)
    export_glb(glb_path)

    if preview_dir:
        os.makedirs(preview_dir, exist_ok=True)
        render_protagonist_preview(os.path.join(preview_dir, "dhaka_protagonist_preview.png"))


if __name__ == "__main__":
    main()
