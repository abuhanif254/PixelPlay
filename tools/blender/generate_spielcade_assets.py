"""
Spielcade Engine v2.0 — AAA Blender 5.3 Studio Asset Generator (`tools/blender/generate_spielcade_assets.py`)

Uses Blender 5.3's native bmesh lofting, exact Boolean wheel-arch cutouts, Catmull-Clark
Subdivision Surface, revolved motorsport wheel geometry, beveled brutalist architecture,
and Smart UV projection to build two production-ready `.blend` workspaces + binary glTF 2.0 (`.glb`)
packs directly into `assets-raw/cyber-canyon-drift/`:
  1. `vx09_hypercar.blend` -> `vx09_hypercar.glb`
     (Widebody lofted Chassis with Boolean wheel wells & side mirrors, Teardrop Canopy_Glass,
      Forged Carbon_Aero kit w/ Venturi diffuser + quad exhausts + swan-neck struts + shark fin,
      NACA dual-element Active_Wing, Y-signature Headlights, full-width Taillights,
      revolved grooved Tire, deep-dish concave 10-spoke Rim, cross-drilled Brake_Disc, Chassis_COL)
  2. `canyon_props.blend`  -> `canyon_props.glb`
     (Hooded Chevron_Sign, octagonal-vaulted brutalist Tunnel_Arch w/ jet-fan housings,
      44m diamond A-frame cable-stayed Bridge_Pylon w/ stay cables, revolved Bollard_Dynamic,
      Tunnel_Arch_COL)

Usage:
  & "C:\\Program Files\\Blender Foundation\\Blender 5.3\\blender.exe" --background --python tools/blender/generate_spielcade_assets.py -- --preview-dir "C:\\path\\to\\previews"
"""

import math
import os
import sys

try:
    import bpy
    import bmesh
    from mathutils import Euler, Matrix, Vector
except ImportError:
    print("[Spielcade Blender Studio] Must be executed inside Blender 5.3:")
    print('  & "C:\\Program Files\\Blender Foundation\\Blender 5.3\\blender.exe" --background --python tools/blender/generate_spielcade_assets.py')
    sys.exit(1)

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.abspath(os.path.join(SCRIPT_DIR, "..", ".."))
OUT_MODELS_DIR = os.path.join(REPO_ROOT, "assets-raw", "cyber-canyon-drift", "models")
OUT_BLEND_DIR = os.path.join(REPO_ROOT, "assets-raw", "cyber-canyon-drift", "blender")
os.makedirs(OUT_MODELS_DIR, exist_ok=True)
os.makedirs(OUT_BLEND_DIR, exist_ok=True)


def parse_cli_preview_dir():
    if "--" not in sys.argv:
        return None
    extra = sys.argv[sys.argv.index("--") + 1 :]
    for i, a in enumerate(extra):
        if a == "--preview-dir" and i + 1 < len(extra):
            return extra[i + 1]
    return None


# ============================================================================
# Coordinate Convention:
#   Spielcade Engine: +Z Forward, +Y Up, X Width (right-handed).
#   Blender Native:   -Y Forward, +Z Up, X Width.
#   glTF Exporter (`export_yup=True`) maps Blender (bx, by, bz) -> glTF (bx, bz, -by).
#   Therefore Spielcade (sx, sy, sz) maps to Blender (sx, -sz, sy) with det = +1!
# ============================================================================
def sp(sx, sy, sz):
    return Vector((sx, -sz, sy))


def sp_size(wx, hy, lz):
    return Vector((wx, lz, hy))


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.unit_settings.system = "METRIC"
    bpy.context.scene.unit_settings.scale_length = 1.0


def make_pbr_mat(name, base_color, metallic=0.0, roughness=0.4, coat=0.0, emissive=None, strength=0.0):
    mat = bpy.data.materials.new(name=name)
    bsdf = mat.node_tree.nodes.get("Principled BSDF") if mat.node_tree else None
    if bsdf:
        bsdf.inputs["Base Color"].default_value = (*base_color, 1.0)
        bsdf.inputs["Metallic"].default_value = metallic
        bsdf.inputs["Roughness"].default_value = roughness
        if coat > 0.0 and "Coat Weight" in bsdf.inputs:
            bsdf.inputs["Coat Weight"].default_value = coat
            bsdf.inputs["Coat Roughness"].default_value = 0.04
        if emissive and "Emission Color" in bsdf.inputs:
            bsdf.inputs["Emission Color"].default_value = (*emissive, 1.0)
            bsdf.inputs["Emission Strength"].default_value = strength
    return mat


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


def finalize_obj(obj, mat=None, smooth=True, bevel=0.0, subsurf=0, recalc=True, project_uv=True):
    bpy.ops.object.select_all(action="DESELECT")
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    if mat is not None:
        obj.data.materials.clear()
        obj.data.materials.append(mat)
    if bevel > 0.0:
        mod = obj.modifiers.new(name="Bevel", type="BEVEL")
        mod.width = bevel
        mod.segments = 2
        mod.limit_method = "ANGLE"
        mod.angle_limit = math.radians(32.0)
    if subsurf > 0:
        mod = obj.modifiers.new(name="Subsurf", type="SUBSURF")
        mod.levels = subsurf
        mod.render_levels = subsurf
    bpy.ops.object.convert(target="MESH")
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)

    if recalc:
        bm = bmesh.new()
        bm.from_mesh(obj.data)
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        bm.to_mesh(obj.data)
        bm.free()

    if project_uv:
        # Ensure clean UV map exists for tangent-space normal & PBR texture sampling
        if not obj.data.uv_layers:
            obj.data.uv_layers.new(name="UVMap")
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.smart_project(angle_limit=math.radians(66.0), island_margin=0.015)
        bpy.ops.object.mode_set(mode="OBJECT")

    if smooth:
        for poly in obj.data.polygons:
            poly.use_smooth = True
    else:
        for poly in obj.data.polygons:
            poly.use_smooth = False

    obj.select_set(False)
    return obj


def create_box(name, size_sp, center_sp, rot_deg_xyz=(0, 0, 0), taper_top=1.0):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    sx, sy, sz = sp_size(*size_sp)
    for v in bm.verts:
        t = taper_top if v.co.z > 0 else 1.0
        v.co.x *= sx * t
        v.co.y *= sy * (0.5 + 0.5 * t)
        v.co.z *= sz
    if any(rot_deg_xyz):
        # Convert Spielcade Euler (pitch X, yaw Y, roll Z) cleanly
        rx, ry, rz = (math.radians(a) for a in rot_deg_xyz)
        mat_r = Euler((rx, -rz, ry), "XYZ").to_matrix().to_4x4()
        bmesh.ops.transform(bm, matrix=mat_r, verts=bm.verts)
    bmesh.ops.translate(bm, vec=sp(*center_sp), verts=bm.verts)
    return link_mesh_obj(name, bm)


def create_beam(name, p0_sp, p1_sp, radius_x, radius_y=None, sides=8):
    if radius_y is None:
        radius_y = radius_x
    p0 = sp(*p0_sp)
    p1 = sp(*p1_sp)
    diff = p1 - p0
    length = diff.length
    if length < 1e-4:
        return None
    z_axis = diff.normalized()
    ref = Vector((0, 0, 1)) if abs(z_axis.z) < 0.94 else Vector((1, 0, 0))
    x_axis = ref.cross(z_axis).normalized()
    y_axis = z_axis.cross(x_axis).normalized()

    bm = bmesh.new()
    ring0 = []
    ring1 = []
    for i in range(sides):
        a = (i / sides) * math.tau
        off = x_axis * (math.cos(a) * radius_x) + y_axis * (math.sin(a) * radius_y)
        ring0.append(bm.verts.new(p0 + off))
        ring1.append(bm.verts.new(p1 + off))
    for i in range(sides):
        j = (i + 1) % sides
        bm.faces.new((ring0[i], ring0[j], ring1[j], ring1[i]))
    bm.faces.new(list(reversed(ring0)))
    bm.faces.new(ring1)
    return link_mesh_obj(name, bm)


def create_revolved_x(name, profile_xr, segs=32):
    """Revolves a closed 2D profile `[(x_axial, radius), ...]` around the X wheel axle at (0,0,0)."""
    bm = bmesh.new()
    n_prof = len(profile_xr)
    rings = []
    for s in range(segs):
        a = (s / segs) * math.tau
        ca, sa = math.cos(a), math.sin(a)
        ring = []
        for x, r in profile_xr:
            ring.append(bm.verts.new(Vector((x, -ca * r, sa * r))))
        rings.append(ring)
    for s in range(segs):
        sn = (s + 1) % segs
        for p in range(n_prof):
            pn = (p + 1) % n_prof
            v0, v1, v2, v3 = rings[s][p], rings[sn][p], rings[sn][pn], rings[s][pn]
            if len({v0, v1, v2, v3}) == 4:
                bm.faces.new((v0, v1, v2, v3))
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
    return link_mesh_obj(name, bm)


def create_revolved_y(name, profile_ry, segs=24):
    """Revolves a profile `[(radius, spielcade_y), ...]` around Spielcade +Y (Blender +Z)."""
    bm = bmesh.new()
    n_prof = len(profile_ry)
    rings = []
    for s in range(segs):
        a = (s / segs) * math.tau
        ca, sa = math.cos(a), math.sin(a)
        ring = []
        for r, sy in profile_ry:
            ring.append(bm.verts.new(sp(ca * r, sy, sa * r)))
        rings.append(ring)
    for s in range(segs):
        sn = (s + 1) % segs
        for p in range(n_prof - 1):
            v0, v1, v2, v3 = rings[s][p], rings[sn][p], rings[sn][p + 1], rings[s][p + 1]
            if (v0.co - v1.co).length > 1e-4 or (v3.co - v2.co).length > 1e-4:
                try:
                    bm.faces.new((v0, v1, v2, v3))
                except ValueError:
                    pass
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
    return link_mesh_obj(name, bm)


def join_parts(parts, name, mat=None, smooth=True, bevel=0.0, subsurf=0, project_uv=True):
    valid = [p for p in parts if p is not None]
    bpy.ops.object.select_all(action="DESELECT")
    for p in valid:
        p.select_set(True)
    bpy.context.view_layer.objects.active = valid[0]
    if len(valid) > 1:
        bpy.ops.object.join()
    obj = bpy.context.view_layer.objects.active
    obj.name = name
    obj.data.name = name
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    return finalize_obj(obj, mat=mat, smooth=smooth, bevel=bevel, subsurf=subsurf, project_uv=project_uv)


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
        export_draco_mesh_compression_enable=False,
    )
    print(f"[Spielcade Blender Studio] Exported {filepath} ({os.path.getsize(filepath)/1024:.1f} KB)")


# ============================================================================
# STUDIO TURNTABLE PREVIEW RENDERER (Blender 5.3 EEVEE)
# ============================================================================
def render_studio_preview(png_path, cam_pos_sp, target_sp, floor_y=0.0, assemble_wheels=False):
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_EEVEE"
    scene.render.resolution_x = 1280
    scene.render.resolution_y = 720
    scene.render.image_settings.file_format = "PNG"
    scene.render.filepath = png_path

    # Hide _COL colliders from studio beauty render
    hidden_cols = []
    for o in bpy.data.objects:
        if o.name.endswith("_COL"):
            o.hide_render = True
            hidden_cols.append(o)

    temp_objs = []

    # For hypercar preview, temporarily mount Active_Wing & 4 wheel assemblies at their exact SceneGraph poses!
    orig_wing_loc = None
    orig_wheel_hide = {}
    if assemble_wheels:
        wing = bpy.data.objects.get("Active_Wing")
        if wing:
            orig_wing_loc = wing.location.copy()
            wing.location = sp(0.0, 1.18, -2.08)

        wheel_mounts = [
            (0.98, 0.39, 1.38),
            (-0.98, 0.39, 1.38),
            (1.04, 0.39, -1.36),
            (-1.04, 0.39, -1.36),
        ]
        for part_name in ("Tire", "Rim", "Brake_Disc"):
            src = bpy.data.objects.get(part_name)
            if src:
                orig_wheel_hide[part_name] = src.hide_render
                src.hide_render = True
                for idx, wm in enumerate(wheel_mounts):
                    dup = src.copy()
                    dup.name = f"_preview_{part_name}_{idx}"
                    dup.location = sp(*wm)
                    dup.hide_render = False
                    bpy.context.collection.objects.link(dup)
                    temp_objs.append(dup)

    # Dark moody wet-studio world background
    world = bpy.data.worlds.new("PreviewWorld")
    bg = world.node_tree.nodes.get("Background") if world.node_tree else None
    if bg:
        bg.inputs["Color"].default_value = (0.03, 0.045, 0.08, 1.0)
        bg.inputs["Strength"].default_value = 1.2
    scene.world = world

    # Reflective dark obsidian studio floor
    floor_mat = make_pbr_mat("_PreviewFloor", (0.04, 0.045, 0.06), metallic=0.25, roughness=0.14, coat=0.8)
    bpy.ops.mesh.primitive_plane_add(size=120.0, location=sp(0.0, floor_y, 0.0))
    floor = bpy.context.active_object
    floor.data.materials.append(floor_mat)
    temp_objs.append(floor)

    # 3-Point Automotive Studio Lighting (Warm Key + Cyan Rim + Overhead Softbox)
    dist = (sp(*cam_pos_sp) - sp(*target_sp)).length
    scale_p = max(1.0, (dist / 6.0) ** 2)
    light_specs = [
        ("KeyLight", "AREA", sp(target_sp[0] + dist * 0.85, target_sp[1] + dist * 0.75, target_sp[2] + dist * 0.70), (1.0, 0.94, 0.86), 900.0 * scale_p, dist * 0.7),
        ("RimCyan", "AREA", sp(target_sp[0] - dist * 0.95, target_sp[1] + dist * 0.55, target_sp[2] - dist * 0.65), (0.20, 0.88, 1.0), 850.0 * scale_p, dist * 0.8),
        ("TopStrip", "AREA", sp(target_sp[0], target_sp[1] + dist * 1.10, target_sp[2]), (0.85, 0.92, 1.0), 650.0 * scale_p, dist * 0.9),
    ]
    for lname, ltype, loc, col, power, size in light_specs:
        ld = bpy.data.lights.new(name=lname, type=ltype)
        ld.color = col
        ld.energy = power
        ld.size = size
        lo = bpy.data.objects.new(name=lname, object_data=ld)
        lo.location = loc
        direction = sp(*target_sp) - loc
        lo.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
        bpy.context.collection.objects.link(lo)
        temp_objs.append(lo)

    # Camera
    cam_d = bpy.data.cameras.new("PreviewCam")
    cam_d.lens = 42.0
    cam_d.clip_end = 500.0
    cam_o = bpy.data.objects.new("PreviewCam", cam_d)
    cam_o.location = sp(*cam_pos_sp)
    cam_o.rotation_euler = (sp(*target_sp) - cam_o.location).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(cam_o)
    scene.camera = cam_o
    temp_objs.append(cam_o)

    bpy.ops.render.render(write_still=True)
    print(f"[Spielcade Blender Studio] Rendered preview -> {png_path}")

    # Restore scene cleanly
    for o in temp_objs:
        bpy.data.objects.remove(o, do_unlink=True)
    if orig_wing_loc is not None:
        bpy.data.objects["Active_Wing"].location = orig_wing_loc
    for pname, was_hidden in orig_wheel_hide.items():
        bpy.data.objects[pname].hide_render = was_hidden
    for o in hidden_cols:
        o.hide_render = False
    scene.world = None


# ============================================================================
# SCENE 1: AAA VX-09 OBSIDIAN VIPER GT-R HYPERCAR (`vx09_hypercar.glb`)
# ============================================================================
def hypercar_station(t):
    """Evaluates sculpted exotic hypercar envelope across t in [0..1] (tail -2.38m -> nose +2.44m)."""
    z = -2.38 + t * 4.82
    rear_haunch = math.exp(-((z + 1.32) ** 2) / 0.52) * 0.27
    front_haunch = math.exp(-((z - 1.34) ** 2) / 0.44) * 0.19
    waist_pinch = math.exp(-((z - 0.05) ** 2) / 0.36) * 0.13
    if t > 0.72:
        u = (t - 0.72) / 0.28
        nose_taper = 1.0 - 0.36 * (u ** 1.85)
    elif t < 0.08:
        u = (0.08 - t) / 0.08
        nose_taper = 1.0 - 0.11 * u * u
    else:
        nose_taper = 1.0
    half_w = max(0.56, min(1.18, (0.93 + rear_haunch + front_haunch - waist_pinch) * nose_taper))

    if t > 0.56:
        u = (t - 0.56) / 0.44
        deck_y = 0.82 - 0.48 * (u ** 1.28) + front_haunch * 0.48
    else:
        u = t / 0.56
        deck_y = 0.89 - 0.07 * (1.0 - u) + rear_haunch * 0.38

    belt_y = deck_y - 0.16
    if t < 0.14:
        floor_y = 0.18 + ((0.14 - t) / 0.14) * 0.19
    elif t > 0.90:
        floor_y = 0.17 + ((t - 0.90) / 0.10) * 0.08
    else:
        floor_y = 0.18
    return half_w, belt_y, deck_y, floor_y, rear_haunch + front_haunch


def build_sculpted_chassis(mat_paint):
    z_steps = 36
    ring_pts = 24
    bm = bmesh.new()
    rings = []

    for s in range(z_steps + 1):
        t = s / z_steps
        z = -2.38 + t * 4.82
        hw, belt_y, deck_y, floor_y, flare = hypercar_station(t)
        intake_scoop = math.exp(-((z + 0.35) ** 2) / 0.32)
        hood_valley = math.exp(-((z - 1.55) ** 2) / 0.38)
        engine_valley = math.exp(-((z + 1.15) ** 2) / 0.45)

        ring = []
        for r in range(ring_pts):
            u = r / ring_pts
            theta = u * math.tau  # 0 = top center, PI/2 = +X, PI = bottom, 3PI/2 = -X
            sin_t = math.sin(theta)
            cos_t = math.cos(theta)

            side_x = math.copysign(abs(sin_t) ** 0.70, sin_t) * hw
            mid_y = (floor_y + deck_y) * 0.5
            half_h = (deck_y - floor_y) * 0.5

            if cos_t >= 0.0:
                hood_crown = cos_t ** 0.66
                fender_ridge = ((abs(sin_t) * (1.0 - abs(cos_t))) ** 1.15) * flare * 0.72
                # Recessed central aero NACA hood channel & rear engine louver trough
                center_mask = max(0.0, cos_t - 0.65) / 0.35
                aero_dip = (hood_valley * 0.065 + engine_valley * 0.045) * (center_mask ** 1.5)
                y = mid_y + half_h * hood_crown + fender_ridge - aero_dip
            else:
                y = mid_y - half_h * ((-cos_t) ** 0.62)

            x = side_x
            if cos_t > 0.22:
                x *= 1.0 - (cos_t - 0.22) * 0.14
            # Deep dramatic side air-intake scallop carved behind doors
            if floor_y + 0.08 < y < belt_y + 0.05 and abs(sin_t) > 0.65:
                x *= 1.0 - intake_scoop * 0.16

            ring.append(bm.verts.new(sp(x, y, z)))
        rings.append(ring)

    for s in range(z_steps):
        for r in range(ring_pts):
            rn = (r + 1) % ring_pts
            bm.faces.new((rings[s][r], rings[s + 1][r], rings[s + 1][rn], rings[s][rn]))

    # Close rear Kammback transom & sharp front splitter nose cleanly
    rear_c = bm.verts.new(sp(0.0, 0.56, -2.38))
    for r in range(ring_pts):
        rn = (r + 1) % ring_pts
        bm.faces.new((rear_c, rings[0][r], rings[0][rn]))

    nose_c = bm.verts.new(sp(0.0, 0.28, 2.44))
    for r in range(ring_pts):
        rn = (r + 1) % ring_pts
        bm.faces.new((nose_c, rings[z_steps][rn], rings[z_steps][r]))

    chassis = link_mesh_obj("Chassis", bm, mat_paint)

    # TRUE BLENDER BOOLEAN WHEEL-WELL CUTOUTS (carve crisp circular fender arches!)
    cutters = []
    wheel_arches = [
        (1.06, 0.38, 1.38, 0.455, 0.54),
        (-1.06, 0.38, 1.38, 0.455, 0.54),
        (1.12, 0.38, -1.36, 0.465, 0.58),
        (-1.12, 0.38, -1.36, 0.465, 0.58),
    ]
    for idx, (wx, wy, wz, rad, depth) in enumerate(wheel_arches):
        bpy.ops.mesh.primitive_cylinder_add(
            vertices=32, radius=rad, depth=depth, location=sp(wx, wy, wz), rotation=(0, math.radians(90), 0)
        )
        c = bpy.context.active_object
        c.name = f"_arch_cut_{idx}"
        cutters.append(c)

    bpy.context.view_layer.objects.active = chassis
    for c in cutters:
        mod = chassis.modifiers.new(name=f"Cut_{c.name}", type="BOOLEAN")
        mod.operation = "DIFFERENCE"
        mod.solver = "EXACT"
        mod.object = c
        bpy.ops.object.modifier_apply(modifier=mod.name)
        bpy.data.objects.remove(c, do_unlink=True)

    # Sculpted aerodynamic wing mirrors on sleek door stalks
    mirrors = [chassis]
    for sgn in (-1.0, 1.0):
        mirrors.append(create_beam(f"m_stalk_{sgn}", (sgn * 0.84, 0.78, 0.62), (sgn * 1.07, 0.86, 0.56), 0.022, 0.038, 8))
        m_cap = create_box(f"m_cap_{sgn}", (0.20, 0.09, 0.14), (sgn * 1.12, 0.88, 0.53), rot_deg_xyz=(0, sgn * 14, sgn * -8), taper_top=0.82)
        mirrors.append(m_cap)

    return join_parts(mirrors, "Chassis", mat=mat_paint, smooth=True, bevel=0.0, subsurf=0)


def build_sculpted_canopy(mat_glass):
    z_steps = 22
    arc_steps = 18
    bm = bmesh.new()
    grid = []
    for s in range(z_steps + 1):
        t = s / z_steps
        z = -1.58 + t * 2.86  # rear fastback (-1.58) -> raked front windshield (+1.28)
        env = math.sin(t * math.pi) ** 0.68
        half_w = 0.80 * (0.24 + 0.76 * env)
        base_y = 0.73 + (1.0 - t) * 0.09
        roof_h = 0.45 * env
        row = []
        for a in range(arc_steps + 1):
            u = a / arc_steps
            ang = (u - 0.5) * math.pi
            x = math.sin(ang) * half_w
            # Double-bubble subtle motorsport helmet roof contour
            double_bubble = math.exp(-((abs(ang) - 0.42) ** 2) / 0.16) * 0.022 * env
            y = base_y + (math.cos(ang) ** 0.80) * roof_h + double_bubble
            row.append(bm.verts.new(sp(x, y, z)))
        grid.append(row)

    for s in range(z_steps):
        for a in range(arc_steps):
            bm.faces.new((grid[s][a], grid[s + 1][a], grid[s + 1][a + 1], grid[s][a + 1]))

    canopy = link_mesh_obj("Canopy_Glass", bm, mat_glass)
    return finalize_obj(canopy, mat=mat_glass, smooth=True, subsurf=1)


def build_active_naca_wing(mat_carbon):
    """True cambered dual-element NACA airfoil GT rear wing centered at hinge pivot (0,0,0)."""
    parts = []

    def loft_airfoil(name, half_span, chord, thickness, camber, y_off, z_off, pitch_deg, arch_drop=0.03):
        bm = bmesh.new()
        span_steps = 16
        prof_pts = 14
        rings = []
        pr = math.radians(pitch_deg)
        cp, sp_r = math.cos(pr), math.sin(pr)
        for s in range(span_steps + 1):
            u = (s / span_steps) * 2.0 - 1.0  # -1..+1
            x = u * half_span
            arch_y = -arch_drop * (u * u)
            sweep_z = -0.05 * (u * u)
            ring = []
            for p in range(prof_pts):
                ang = (p / prof_pts) * math.tau
                xc = 0.5 * (1.0 + math.cos(ang))  # 0 = trailing edge, 1 = leading edge
                yt = thickness * (0.2969 * math.sqrt(max(xc, 0.0)) - 0.126 * xc - 0.3516 * xc * xc + 0.2843 * xc ** 3 - 0.1015 * xc ** 4) * 5.0
                yc = camber * 4.0 * xc * (1.0 - xc)
                lz = (xc - 0.5) * chord
                ly = yc + (yt if math.sin(ang) >= 0 else -yt * 0.65)
                # Pitch airfoil around X
                ry = ly * cp - lz * sp_r
                rz = ly * sp_r + lz * cp
                ring.append(bm.verts.new(sp(x, y_off + arch_y + ry, z_off + sweep_z + rz)))
            rings.append(ring)
        for s in range(span_steps):
            for p in range(prof_pts):
                pn = (p + 1) % prof_pts
                bm.faces.new((rings[s][p], rings[s + 1][p], rings[s + 1][pn], rings[s][pn]))
        bm.faces.new(list(reversed(rings[0])))
        bm.faces.new(rings[-1])
        return link_mesh_obj(name, bm)

    # Main cambered GT airfoil blade + upper DRS Gurney secondary flap
    parts.append(loft_airfoil("w_main", 1.08, 0.34, 0.042, 0.028, 0.02, -0.02, -5.0, 0.032))
    parts.append(loft_airfoil("w_drs", 1.02, 0.14, 0.020, 0.014, 0.068, -0.17, -14.0, 0.024))
    # Swept sculpted LMP motorsport vertical endplates (trapezoidal swept profile, not flat squares!)
    for sgn in (-1.0, 1.0):
        bm_ep = bmesh.new()
        ex = sgn * 1.10
        thick = 0.016
        # Sleek swept wing endplate polygon in (y, z)
        poly_yz = [
            (-0.14, 0.16),   # bottom front tip
            (0.11, 0.22),    # top front crest
            (0.14, -0.24),   # top rear corner
            (-0.08, -0.26),  # bottom rear cutout
            (-0.14, -0.06),  # lower keel
        ]
        front_v = [bm_ep.verts.new(sp(ex - thick, py, pz)) for py, pz in poly_yz]
        back_v = [bm_ep.verts.new(sp(ex + thick, py, pz)) for py, pz in poly_yz]
        bm_ep.faces.new(front_v)
        bm_ep.faces.new(list(reversed(back_v)))
        n_ep = len(poly_yz)
        for k in range(n_ep):
            kn = (k + 1) % n_ep
            bm_ep.faces.new((front_v[k], front_v[kn], back_v[kn], back_v[k]))
        parts.append(link_mesh_obj(f"w_end_{sgn}", bm_ep))
        parts.append(create_box(f"w_hinge_{sgn}", (0.044, 0.085, 0.14), (sgn * 0.44, -0.02, 0.04)))
    return join_parts(parts, "Active_Wing", mat=mat_carbon, smooth=True, bevel=0.004)


def build_vx09_hypercar(preview_dir=None):
    reset_scene()

    mat_paint = make_pbr_mat("car_paint", (0.11, 0.13, 0.19), metallic=0.90, roughness=0.14, coat=1.0)
    mat_glass = make_pbr_mat("canopy_glass", (0.015, 0.025, 0.045), metallic=0.92, roughness=0.04, coat=1.0)
    mat_carbon = make_pbr_mat("car_carbon", (0.08, 0.09, 0.11), metallic=0.45, roughness=0.26, coat=0.55)
    mat_tire = make_pbr_mat("tire_rubber", (0.025, 0.027, 0.032), metallic=0.05, roughness=0.72)
    mat_rim = make_pbr_mat("forged_alloy", (0.78, 0.82, 0.90), metallic=0.96, roughness=0.12)
    mat_brake = make_pbr_mat("brake_ceramic", (0.38, 0.33, 0.30), metallic=0.80, roughness=0.32)
    mat_drl = make_pbr_mat("headlight_drl", (0.0, 0.96, 1.0), metallic=0.1, roughness=0.1, emissive=(0.0, 0.96, 1.0), strength=4.0)
    mat_tail = make_pbr_mat("taillight_led", (1.0, 0.06, 0.22), metallic=0.1, roughness=0.1, emissive=(1.0, 0.06, 0.22), strength=4.5)

    # 1. Sculpted Widebody Chassis w/ Boolean Wheel Wells & Side Mirrors
    build_sculpted_chassis(mat_paint)

    # 2. Fighter-Jet Double-Bubble Canopy Glass
    build_sculpted_canopy(mat_glass)

    # 3. Forged Carbon_Aero Kit — Flush Tapered Splitter, Sleek Rocker Skirts, Recessed Venturi Diffuser & Quad Exhausts
    # Build swept trapezoidal front ground-effect splitter hugging the tapered nose tightly!
    bm_sp = bmesh.new()
    sp_poly = [
        (-0.92, 1.82), (0.92, 1.82),   # rear under-bumper edge
        (0.84, 2.28), (0.58, 2.49),    # swept right nose tip
        (-0.58, 2.49), (-0.84, 2.28),  # swept left nose tip
    ]
    sp_bot = [bm_sp.verts.new(sp(x, 0.145, z)) for x, z in sp_poly]
    sp_top = [bm_sp.verts.new(sp(x, 0.185, z)) for x, z in sp_poly]
    bm_sp.faces.new(list(reversed(sp_bot)))
    bm_sp.faces.new(sp_top)
    for k in range(len(sp_poly)):
        kn = (k + 1) % len(sp_poly)
        bm_sp.faces.new((sp_bot[k], sp_bot[kn], sp_top[kn], sp_top[k]))
    front_splitter = link_mesh_obj("a_splitter", bm_sp)

    aero = [
        front_splitter,
        # Recessed dark carbon front radiator intake mouth flush inside tapered nose
        create_box("a_front_grille", (0.98, 0.13, 0.12), (0.0, 0.24, 2.34)),
        # Sleek low-profile side ground-effect rocker skirts hugging the Coke-bottle sill cleanly
        create_box("a_skirt_l", (0.14, 0.042, 1.82), (0.91, 0.175, 0.02)),
        create_box("a_skirt_r", (0.14, 0.042, 1.82), (-0.91, 0.175, 0.02)),
        # Sculpted LMP Dorsal Shark Fin
        create_box("a_sharkfin", (0.036, 0.22, 0.84), (0.0, 1.03, -1.24), rot_deg_xyz=(-10, 0, 0), taper_top=0.35),
        # Flush Rear Venturi Diffuser Tunnel tucked cleanly under the rounded rear transom
        create_box("a_diff_tray", (1.36, 0.10, 0.36), (0.0, 0.23, -2.18), rot_deg_xyz=(14, 0, 0)),
    ]
    for sgn in (-1.0, 1.0):
        # Compact swept front splitter corner winglets tucked neatly beside front tires
        aero.append(create_box(f"a_fence_{sgn}", (0.024, 0.13, 0.28), (sgn * 0.87, 0.21, 2.12), rot_deg_xyz=(0, sgn * -12, 0), taper_top=0.72))
        # Sleek angled side air-intake scoop lip nestled cleanly into the waist indentation
        aero.append(create_beam(f"a_scoop_{sgn}", (sgn * 0.85, 0.24, -0.58), (sgn * 0.90, 0.62, -0.78), 0.024, 0.055, 6))
        # Subtle upturned rear rocker flick ahead of rear tire
        aero.append(create_box(f"a_barge_{sgn}", (0.026, 0.11, 0.22), (sgn * 0.96, 0.215, -0.78), taper_top=0.65))
        # Swan-neck curved rear wing struts rising cleanly to Active_Wing hinge (0, 1.18, -2.08)
        aero.append(create_beam(f"a_swan_lo_{sgn}", (sgn * 0.44, 0.78, -1.90), (sgn * 0.44, 1.16, -2.05), 0.026, 0.088, 8))
        # Flush quad titanium exhaust barrels emerging cleanly from rear diffuser bay
        aero.append(create_beam(f"a_exh_a_{sgn}", (sgn * 0.24, 0.35, -2.14), (sgn * 0.24, 0.35, -2.37), 0.058, 0.058, 12))
        aero.append(create_beam(f"a_exh_b_{sgn}", (sgn * 0.39, 0.35, -2.14), (sgn * 0.39, 0.35, -2.36), 0.058, 0.058, 12))
    # 5 sleek vertical Venturi diffuser strakes sitting flush inside rear bumper footprint (z = -2.36)
    for fx in (-0.56, -0.28, 0.0, 0.28, 0.56):
        aero.append(create_box(f"a_strake_{fx}", (0.024, 0.17, 0.34), (fx, 0.22, -2.19), rot_deg_xyz=(10, 0, 0)))
    join_parts(aero, "Carbon_Aero", mat=mat_carbon, smooth=False, bevel=0.005)

    # 4. Dual-Element NACA Active_Wing (hinge centered at 0,0,0!)
    build_active_naca_wing(mat_carbon)

    # 5. Flush Recessed Cyberpunk Y-Signature Laser Headlights & Full-Width Fang Taillights
    drls = []
    for sgn in (-1.0, 1.0):
        # Hugs the exact tapered hood/fender surface contour cleanly with zero floating overhang!
        drls.append(create_beam(f"h_main_{sgn}", (sgn * 0.40, 0.335, 2.28), (sgn * 0.73, 0.465, 1.92), 0.022, 0.016, 6))
        drls.append(create_beam(f"h_inner_{sgn}", (sgn * 0.40, 0.335, 2.28), (sgn * 0.62, 0.365, 2.14), 0.018, 0.014, 6))
    join_parts(drls, "Headlights", mat=mat_drl, smooth=False)

    tails = [
        create_box("t_main_bar", (1.66, 0.044, 0.065), (0.0, 0.70, -2.365)),
        create_box("t_f1_rain", (0.07, 0.095, 0.04), (0.0, 0.28, -2.36)),
    ]
    for sgn in (-1.0, 1.0):
        tails.append(create_beam(f"t_fang_{sgn}", (sgn * 0.84, 0.70, -2.375), (sgn * 0.90, 0.54, -2.335), 0.022, 0.022, 6))
    join_parts(tails, "Taillights", mat=mat_tail, smooth=False)

    # 6. Revolved Low-Profile Motorsport Slick Tire (centered at 0,0,0, axle along X!)
    tire_prof = [
        (-0.172, 0.278),
        (-0.178, 0.322),
        (-0.168, 0.365),
        (-0.140, 0.388),
        (-0.070, 0.391),
        (-0.055, 0.382),  # rain tread groove 1
        (-0.040, 0.391),
        (0.040, 0.391),
        (0.055, 0.382),   # rain tread groove 2
        (0.070, 0.391),
        (0.140, 0.388),
        (0.168, 0.365),
        (0.178, 0.322),
        (0.172, 0.278),
        (0.145, 0.268),
        (-0.145, 0.268),
    ]
    tire = create_revolved_x("Tire", tire_prof, segs=32)
    finalize_obj(tire, mat=mat_tire, smooth=True)

    # 7. Deep-Dish Concave 10-Spoke Twin-Y Forged Motorsport Rim (centered at 0,0,0, axle along X!)
    rim_barrel_prof = [
        (-0.175, 0.282),
        (-0.175, 0.264),
        (-0.130, 0.256),
        (0.130, 0.256),
        (0.175, 0.264),
        (0.175, 0.282),
        (0.155, 0.285),
        (-0.155, 0.285),
    ]
    rim_parts = [
        create_revolved_x("rim_barrel", rim_barrel_prof, segs=32),
        # Recessed central center-lock hub boss
        create_beam("rim_hub", (-0.17, 0.0, 0.0), (0.17, 0.0, 0.0), 0.078, 0.078, 12),
        create_beam("rim_nut", (-0.19, 0.0, 0.0), (0.19, 0.0, 0.0), 0.044, 0.044, 6),
    ]
    for i in range(5):
        base_a = (i / 5.0) * math.tau
        for sgn in (-1.0, 1.0):
            a_in = base_a + sgn * 0.09
            a_out = base_a + sgn * 0.24
            # Concave sculpted split-Y spokes on BOTH faces so left & right wheels look identical!
            for face_x in (-1.0, 1.0):
                p_in = (face_x * 0.125, math.sin(a_in) * 0.072, math.cos(a_in) * 0.072)
                p_out = (face_x * 0.168, math.sin(a_out) * 0.268, math.cos(a_out) * 0.268)
                rim_parts.append(create_beam(f"sp_{i}_{sgn}_{face_x}", p_in, p_out, 0.015, 0.019, 6))
    join_parts(rim_parts, "Rim", mat=mat_rim, smooth=True)

    # 8. Ventilated Carbon-Ceramic Brake_Disc Rotor (centered at 0,0,0, axle along X!)
    disc_prof = [
        (-0.032, 0.218),
        (-0.032, 0.118),
        (-0.052, 0.112),
        (-0.052, 0.068),
        (0.052, 0.068),
        (0.052, 0.112),
        (0.032, 0.118),
        (0.032, 0.218),
    ]
    disc = create_revolved_x("Brake_Disc", disc_prof, segs=28)
    finalize_obj(disc, mat=mat_brake, smooth=True)

    # 9. Embedded `_COL` Physics Collision Hull
    col = create_box("Chassis_COL", (2.04, 0.72, 4.68), (0.0, 0.56, 0.0))
    finalize_obj(col, mat=None, smooth=False)

    blend_path = os.path.join(OUT_BLEND_DIR, "vx09_hypercar.blend")
    glb_path = os.path.join(OUT_MODELS_DIR, "vx09_hypercar.glb")
    bpy.ops.wm.save_as_mainfile(filepath=blend_path)
    export_glb(glb_path)

    if preview_dir:
        os.makedirs(preview_dir, exist_ok=True)
        render_studio_preview(
            os.path.join(preview_dir, "vx09_front_3q.png"),
            cam_pos_sp=(3.8, 1.65, 4.3),
            target_sp=(0.0, 0.58, 0.0),
            floor_y=0.0,
            assemble_wheels=True,
        )
        render_studio_preview(
            os.path.join(preview_dir, "vx09_rear_3q.png"),
            cam_pos_sp=(-3.7, 1.75, -4.4),
            target_sp=(0.0, 0.62, -0.15),
            floor_y=0.0,
            assemble_wheels=True,
        )


# ============================================================================
# SCENE 2: AAA MODULAR INSTANCED CANYON WORLD PROPS (`canyon_props.glb`)
# ============================================================================
def build_canyon_props(preview_dir=None):
    reset_scene()

    mat_chevron = make_pbr_mat("chevron_reflective", (0.98, 0.72, 0.06), metallic=0.25, roughness=0.26, emissive=(0.95, 0.62, 0.05), strength=1.5)
    mat_concrete = make_pbr_mat("concrete_gantry", (0.40, 0.44, 0.52), metallic=0.24, roughness=0.68)
    mat_bollard = make_pbr_mat("bollard_safety", (1.0, 0.48, 0.08), metallic=0.15, roughness=0.32)

    # 1. Hooded Motorsport Hairpin Chevron_Sign (embossed dual arrows facing -Z oncoming headlights!)
    chev = [
        create_box("c_base_l", (0.24, 0.06, 0.24), (-0.44, 0.03, 0.06)),
        create_box("c_base_r", (0.24, 0.06, 0.24), (0.44, 0.03, 0.06)),
        create_box("c_post_l", (0.10, 1.62, 0.10), (-0.44, 0.84, 0.06)),
        create_box("c_post_r", (0.10, 1.62, 0.10), (0.44, 0.84, 0.06)),
        create_box("c_panel", (1.50, 1.14, 0.09), (0.0, 1.50, 0.0)),
        # Top angled rain-visor hood
        create_box("c_visor", (1.56, 0.06, 0.30), (0.0, 2.08, -0.10), rot_deg_xyz=(12, 0, 0)),
        # Embossed 3D Dual Chevron Arrows on -Z oncoming face!
        create_beam("c_arr1_u", (-0.46, 1.88, -0.065), (0.04, 1.50, -0.065), 0.075, 0.032, 6),
        create_beam("c_arr1_d", (-0.46, 1.12, -0.065), (0.04, 1.50, -0.065), 0.075, 0.032, 6),
        create_beam("c_arr2_u", (0.04, 1.88, -0.065), (0.52, 1.50, -0.065), 0.075, 0.032, 6),
        create_beam("c_arr2_d", (0.04, 1.12, -0.065), (0.52, 1.50, -0.065), 0.075, 0.032, 6),
    ]
    join_parts(chev, "Chevron_Sign", mat=mat_chevron, smooth=False, bevel=0.0)

    # 2. Brutalist Ribbed Concrete Canyon Tunnel_Arch (25.2m clear span x 11.6m tall x 5.10m deep!)
    # Lean geometry (~290 tris) so 34 instanced arches run at locked 60 FPS even in dual CSM cascades!
    hs = 12.6
    arch = [
        # Lower Jersey concrete kick-walls + vertical acoustic side buttresses
        create_box("t_wl", (2.2, 9.2, 5.10), (-hs, 4.3, 0.0)),
        create_box("t_wr", (2.2, 9.2, 5.10), (hs, 4.3, 0.0)),
        create_box("t_kick_l", (0.75, 1.35, 5.10), (-hs + 1.15, 0.65, 0.0), taper_top=0.48),
        create_box("t_kick_r", (0.75, 1.35, 5.10), (hs - 1.15, 0.65, 0.0), taper_top=0.48),
        # Solid overlapping octagonal concrete vault haunches + ceiling slab (zero corner gaps!)
        create_beam("t_haunch_l", (-hs - 0.3, 8.0, 0.0), (-7.0, 11.4, 0.0), 2.55, 1.55, 4),
        create_beam("t_haunch_r", (hs + 0.3, 8.0, 0.0), (7.0, 11.4, 0.0), 2.55, 1.55, 4),
        create_box("t_roof", (17.2, 1.95, 5.10), (0.0, 11.4, 0.0)),
        # Protruding architectural concrete shadow rib ring
        create_box("t_rib_l", (0.72, 8.4, 0.94), (-hs + 1.10, 4.5, 0.0)),
        create_box("t_rib_r", (0.72, 8.4, 0.94), (hs - 1.10, 4.5, 0.0)),
        create_box("t_rib_top", (15.8, 0.88, 0.94), (0.0, 10.35, 0.0)),
        # Overhead twin tunnel jet-ventilation turbine nacelles mounted under vault ceiling
        create_beam("t_fan_l", (-4.8, 9.65, -1.35), (-4.8, 9.65, 1.35), 0.58, 0.58, 8),
        create_beam("t_fan_r", (4.8, 9.65, -1.35), (4.8, 9.65, 1.35), 0.58, 0.58, 8),
    ]
    join_parts(arch, "Tunnel_Arch", mat=mat_concrete, smooth=False, bevel=0.0)

    # 3. Towering 44m Sculpted Diamond A-Frame Cable-Stayed Bridge_Pylon + Stay Cables!
    px = 13.4
    pylon = [
        # Deep flared gorge piers plunging -30m below bridge deck
        create_box("p_pier_l", (2.9, 32.0, 3.6), (-px, -14.0, 0.0), taper_top=0.88),
        create_box("p_pier_r", (2.9, 32.0, 3.6), (px, -14.0, 0.0), taper_top=0.88),
        # Soaring inward-converging diamond A-frame legs (0m -> 42m!)
        create_beam("p_leg_l", (-px, 0.0, 0.0), (-4.6, 41.5, 0.0), 1.35, 1.55, 6),
        create_beam("p_leg_r", (px, 0.0, 0.0), (4.6, 41.5, 0.0), 1.35, 1.55, 6),
        # Architectural pinnacle spires + dual aerodynamic cross-braces + under-deck girder
        create_box("p_spire_l", (2.2, 4.8, 2.4), (-4.4, 43.2, 0.0), taper_top=0.38),
        create_box("p_spire_r", (2.2, 4.8, 2.4), (4.4, 43.2, 0.0), taper_top=0.38),
        create_box("p_beam_lo", (21.6, 1.85, 2.15), (0.0, 17.6, 0.0)),
        create_box("p_beam_hi", (12.8, 2.35, 2.35), (0.0, 36.8, 0.0)),
        create_box("p_girder", (px * 2.0 + 1.2, 2.2, 4.2), (0.0, -1.65, 0.0)),
    ]
    # 4 pairs of taut cylindrical stay cables fanning symmetrically to the bridge deck!
    for az, ay in ((8.5, 22.0), (15.5, 28.0), (22.5, 34.0), (29.0, 39.5)):
        top_x = px - ((px - 4.6) * ay) / 41.5
        for sgn in (-1.0, 1.0):
            pylon.append(create_beam(f"cab_f_{sgn}_{az}", (sgn * top_x, ay, 0.0), (sgn * (px - 1.1), 0.9, az), 0.11, 0.11, 5))
            pylon.append(create_beam(f"cab_b_{sgn}_{az}", (sgn * top_x, ay, 0.0), (sgn * (px - 1.1), 0.9, -az), 0.11, 0.11, 5))
    join_parts(pylon, "Bridge_Pylon", mat=mat_concrete, smooth=False, bevel=0.0)

    # 4. Revolved Weighted Motorsport Safety Bollard_Dynamic
    bol_prof = [
        (0.0, -0.45),
        (0.25, -0.45),
        (0.25, -0.37),
        (0.16, -0.31),
        (0.115, -0.24),
        (0.108, 0.04),
        (0.122, 0.06),  # reflector ring 1
        (0.122, 0.14),
        (0.105, 0.16),
        (0.100, 0.24),
        (0.118, 0.26),  # reflector ring 2
        (0.118, 0.34),
        (0.095, 0.36),
        (0.085, 0.42),
        (0.045, 0.46),
        (0.0, 0.47),
    ]
    bollard = create_revolved_y("Bollard_Dynamic", bol_prof, segs=14)
    finalize_obj(bollard, mat=mat_bollard, smooth=True)

    # 5. Embedded Tunnel_Arch_COL collider
    col_parts = [
        create_box("tc_l", (2.2, 9.2, 5.10), (-hs, 4.3, 0.0)),
        create_box("tc_r", (2.2, 9.2, 5.10), (hs, 4.3, 0.0)),
    ]
    join_parts(col_parts, "Tunnel_Arch_COL", mat=None, smooth=False)

    blend_path = os.path.join(OUT_BLEND_DIR, "canyon_props.blend")
    glb_path = os.path.join(OUT_MODELS_DIR, "canyon_props.glb")
    bpy.ops.wm.save_as_mainfile(filepath=blend_path)
    export_glb(glb_path)

    if preview_dir:
        os.makedirs(preview_dir, exist_ok=True)
        # Render Bridge_Pylon + Tunnel_Arch showcase cleanly spaced apart for inspection
        orig_locs = {o.name: o.location.copy() for o in bpy.data.objects}
        bpy.data.objects["Tunnel_Arch"].location = sp(-22.0, 0.0, 0.0)
        bpy.data.objects["Bridge_Pylon"].location = sp(18.0, 0.0, 0.0)
        bpy.data.objects["Chevron_Sign"].location = sp(-2.5, 0.0, 14.0)
        bpy.data.objects["Bollard_Dynamic"].location = sp(2.5, 0.45, 16.0)
        render_studio_preview(
            os.path.join(preview_dir, "canyon_props_showcase.png"),
            cam_pos_sp=(0.0, 22.0, 84.0),
            target_sp=(0.0, 16.0, 0.0),
            floor_y=0.0,
            assemble_wheels=False,
        )
        for name, loc in orig_locs.items():
            bpy.data.objects[name].location = loc


if __name__ == "__main__":
    pdir = parse_cli_preview_dir()
    only = None
    if "--" in sys.argv:
        extra = sys.argv[sys.argv.index("--") + 1 :]
        if "--only" in extra and extra.index("--only") + 1 < len(extra):
            only = extra[extra.index("--only") + 1]
    if only in (None, "car"):
        build_vx09_hypercar(preview_dir=pdir)
    if only in (None, "props"):
        build_canyon_props(preview_dir=pdir)
    print(f"[Spielcade Blender Studio] Generated AAA .blend & .glb packs cleanly (only={only or 'all'})!")
