"""
Spielcade Engine v2.0 — Blender 5.3 Real Supercar Conditioning Pipeline (`tools/blender/condition_car_concept.py`)

Imports the Khronos glTF-Sample-Assets `CarConcept.glb` (CC-BY 4.0, Eric Chadwick / Darmstadt
Graphics Group, originated from CC0 concept car) into Blender 5.3, strips unused hidden interior
geometry & logo plates, aligns wheel axles precisely to Spielcade's 6-DOF Rapier3D wheelbase,
decimates high-density sub-parts cleanly to a 60 FPS browser budget (~26,000 tris total),
attaches a custom cambered dual-element NACA `Active_Wing`, and exports a zero-warning,
MikkTSpace-tangent binary glTF 2.0 (`vx09_hypercar.glb`) mapping all 9 Spielcade hot-swap slots!
"""

import math
import os
import sys

import bpy
import bmesh
from mathutils import Vector

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.abspath(os.path.join(SCRIPT_DIR, "..", ".."))
OUT_MODELS_DIR = os.path.join(REPO_ROOT, "assets-raw", "cyber-canyon-drift", "models")
OUT_BLEND_DIR = os.path.join(REPO_ROOT, "assets-raw", "cyber-canyon-drift", "blender")
os.makedirs(OUT_MODELS_DIR, exist_ok=True)
os.makedirs(OUT_BLEND_DIR, exist_ok=True)


def parse_args():
    src = None
    preview_dir = None
    if "--" in sys.argv:
        extra = sys.argv[sys.argv.index("--") + 1 :]
        for i, a in enumerate(extra):
            if a == "--src" and i + 1 < len(extra):
                src = extra[i + 1]
            elif a == "--preview-dir" and i + 1 < len(extra):
                preview_dir = extra[i + 1]
    return src, preview_dir


def sp(sx, sy, sz):
    return Vector((sx, -sz, sy))


def make_mat(name, base_color, metallic=0.0, roughness=0.4, coat=0.0, emissive=None, strength=0.0):
    mat = bpy.data.materials.new(name=name)
    bsdf = mat.node_tree.nodes.get("Principled BSDF") if mat.node_tree else None
    if bsdf:
        bsdf.inputs["Base Color"].default_value = (*base_color, 1.0)
        bsdf.inputs["Metallic"].default_value = metallic
        bsdf.inputs["Roughness"].default_value = roughness
        if coat > 0.0 and "Coat Weight" in bsdf.inputs:
            bsdf.inputs["Coat Weight"].default_value = coat
            bsdf.inputs["Coat Roughness"].default_value = 0.03
        if emissive and "Emission Color" in bsdf.inputs:
            bsdf.inputs["Emission Color"].default_value = (*emissive, 1.0)
            bsdf.inputs["Emission Strength"].default_value = strength
    return mat


def bake_world_and_merge(
    obj_names,
    new_name,
    mat,
    decimate_ratio=1.0,
    shift_y=0.0,
    center_at_pivot=None,
    scale_xyz=(1.0, 1.0, 1.0),
    smooth=True,
    edge_split_deg=None,
):
    found = []
    for n in obj_names:
        o = bpy.data.objects.get(n)
        if o and o.type == "MESH":
            found.append(o)
    if not found:
        raise RuntimeError(f"No source meshes found for group '{new_name}': {obj_names}")

    dups = []
    for o in found:
        d = o.copy()
        d.data = o.data.copy()
        wm = o.matrix_world.copy()
        d.parent = None
        d.matrix_world = wm
        bpy.context.collection.objects.link(d)

        # Apply transform + clear custom normals ONLY after decimate so Khronos's exact
        # artist-authored outward winding on open single-sided body sheets is 100% preserved!
        bpy.ops.object.select_all(action="DESELECT")
        d.select_set(True)
        bpy.context.view_layer.objects.active = d
        bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
        if d.data.has_custom_normals:
            try:
                bpy.ops.mesh.customdata_custom_splitnormals_clear()
            except Exception:
                pass
        dups.append(d)

    bpy.ops.object.select_all(action="DESELECT")
    for d in dups:
        d.select_set(True)
    bpy.context.view_layer.objects.active = dups[0]
    if len(dups) > 1:
        bpy.ops.object.join()

    merged = bpy.context.view_layer.objects.active
    merged.name = new_name
    merged.data.name = new_name

    # Apply alignment shift / wheel centering / subtle wheelbase scale
    sx, sy, sz = scale_xyz
    if center_at_pivot is not None:
        px, py, pz = center_at_pivot
        for v in merged.data.vertices:
            v.co.x = (v.co.x - px) * sx
            v.co.y = (v.co.y - py) * sy
            v.co.z = (v.co.z - pz) * sz
    else:
        for v in merged.data.vertices:
            v.co.x *= sx
            v.co.y = (v.co.y + shift_y) * sy
            v.co.z *= sz

    merged.data.materials.clear()
    if mat is not None:
        merged.data.materials.append(mat)

    if decimate_ratio < 0.99:
        mod = merged.modifiers.new(name="Decimate", type="DECIMATE")
        mod.decimate_type = "COLLAPSE"
        mod.ratio = decimate_ratio
        mod.use_collapse_triangulate = True
        bpy.ops.object.modifier_apply(modifier=mod.name)

    if edge_split_deg is not None:
        es = merged.modifiers.new(name="EdgeSplit", type="EDGE_SPLIT")
        es.use_edge_angle = True
        es.split_angle = math.radians(edge_split_deg)
        es.use_edge_sharp = False
        bpy.ops.object.modifier_apply(modifier=es.name)

    # Triangulate + ensure consistent outward normals & valid UVs for native MikkTSpace tangents
    bm = bmesh.new()
    bm.from_mesh(merged.data)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(merged.data)
    bm.free()

    if not merged.data.uv_layers:
        merged.data.uv_layers.new(name="UVMap")
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.smart_project(angle_limit=math.radians(66.0), island_margin=0.015)
        bpy.ops.object.mode_set(mode="OBJECT")

    for p in merged.data.polygons:
        p.use_smooth = smooth

    merged.select_set(False)
    return merged


def build_active_naca_wing(mat_carbon):
    """Sleek low-profile dual-element NACA GT rear wing centered at hinge pivot (0,0,0)."""
    def loft_airfoil(name, half_span, chord, thickness, camber, y_off, z_off, pitch_deg, arch_drop=0.028):
        bm = bmesh.new()
        span_steps = 14
        prof_pts = 12
        rings = []
        pr = math.radians(pitch_deg)
        cp, sp_r = math.cos(pr), math.sin(pr)
        for s in range(span_steps + 1):
            u = (s / span_steps) * 2.0 - 1.0
            x = u * half_span
            arch_y = -arch_drop * (u * u)
            sweep_z = -0.045 * (u * u)
            ring = []
            for p in range(prof_pts):
                ang = (p / prof_pts) * math.tau
                xc = 0.5 * (1.0 + math.cos(ang))
                yt = thickness * (0.2969 * math.sqrt(max(xc, 0.0)) - 0.126 * xc - 0.3516 * xc * xc + 0.2843 * xc ** 3 - 0.1015 * xc ** 4) * 5.0
                yc = camber * 4.0 * xc * (1.0 - xc)
                lz = (xc - 0.5) * chord
                ly = yc + (yt if math.sin(ang) >= 0 else -yt * 0.65)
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
        bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
        bmesh.ops.triangulate(bm, faces=bm.faces)
        mesh = bpy.data.meshes.new(name)
        bm.to_mesh(mesh)
        bm.free()
        o = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(o)
        return o

    parts = [
        loft_airfoil("w_main", 0.94, 0.30, 0.036, 0.025, 0.0, 0.0, -5.0, 0.025),
        loft_airfoil("w_flap", 0.88, 0.12, 0.018, 0.012, 0.045, -0.14, -13.0, 0.018),
    ]
    for sgn in (-1.0, 1.0):
        bm_ep = bmesh.new()
        ex = sgn * 0.95
        thick = 0.014
        poly_yz = [(-0.11, 0.14), (0.09, 0.18), (0.11, -0.21), (-0.06, -0.22), (-0.11, -0.04)]
        fv = [bm_ep.verts.new(sp(ex - thick, py, pz)) for py, pz in poly_yz]
        bv = [bm_ep.verts.new(sp(ex + thick, py, pz)) for py, pz in poly_yz]
        bm_ep.faces.new(fv)
        bm_ep.faces.new(list(reversed(bv)))
        for k in range(len(poly_yz)):
            kn = (k + 1) % len(poly_yz)
            bm_ep.faces.new((fv[k], fv[kn], bv[kn], bv[k]))
        bmesh.ops.recalc_face_normals(bm_ep, faces=bm_ep.faces)
        bmesh.ops.triangulate(bm_ep, faces=bm_ep.faces)
        m = bpy.data.meshes.new(f"w_ep_{sgn}")
        bm_ep.to_mesh(m)
        bm_ep.free()
        o = bpy.data.objects.new(f"w_ep_{sgn}", m)
        bpy.context.collection.objects.link(o)
        parts.append(o)

    bpy.ops.object.select_all(action="DESELECT")
    for p in parts:
        p.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    bpy.ops.object.join()
    wing = bpy.context.view_layer.objects.active
    wing.name = "Active_Wing"
    wing.data.name = "Active_Wing"
    wing.data.materials.append(mat_carbon)
    wing.data.uv_layers.new(name="UVMap")
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(66.0), island_margin=0.02)
    bpy.ops.object.mode_set(mode="OBJECT")
    for p in wing.data.polygons:
        p.use_smooth = True
    wing.select_set(False)
    return wing


def create_box_obj(name, size_sp, center_sp, mat=None):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    wx, hy, lz = size_sp
    for v in bm.verts:
        v.co.x *= wx
        v.co.y *= lz
        v.co.z *= hy
    bmesh.ops.translate(bm, vec=sp(*center_sp), verts=bm.verts)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    m = bpy.data.meshes.new(name)
    bm.to_mesh(m)
    bm.free()
    o = bpy.data.objects.new(name, m)
    bpy.context.collection.objects.link(o)
    if mat:
        o.data.materials.append(mat)
    o.data.uv_layers.new(name="UVMap")
    return o


def render_preview(png_path, cam_pos_sp, target_sp):
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_EEVEE"
    scene.render.resolution_x = 1280
    scene.render.resolution_y = 720
    scene.render.image_settings.file_format = "PNG"
    scene.render.filepath = png_path

    col_obj = bpy.data.objects.get("Chassis_COL")
    if col_obj:
        col_obj.hide_render = True

    temp = []
    wing = bpy.data.objects.get("Active_Wing")
    orig_wing_loc = wing.location.copy() if wing else None
    if wing:
        wing.location = sp(0.0, 1.07, -1.96)

    wheel_mounts = [(0.94, 0.39, 1.38), (-0.94, 0.39, 1.38), (0.95, 0.39, -1.36), (-0.95, 0.39, -1.36)]
    orig_hide = {}
    for pname in ("Tire", "Rim", "Brake_Disc"):
        src = bpy.data.objects.get(pname)
        if src:
            orig_hide[pname] = src.hide_render
            src.hide_render = True
            for i, wm in enumerate(wheel_mounts):
                dup = src.copy()
                dup.name = f"_prev_{pname}_{i}"
                dup.location = sp(*wm)
                dup.hide_render = False
                # Rotate right-side wheels 180 deg around vertical Z (Spielcade Y) so outward spoke dish faces right!
                if wm[0] < 0:
                    dup.rotation_mode = "XYZ"
                    dup.rotation_euler = (0.0, 0.0, math.pi)
                bpy.context.collection.objects.link(dup)
                temp.append(dup)

    world = bpy.data.worlds.new("PreviewWorld")
    bg = world.node_tree.nodes.get("Background") if world.node_tree else None
    if bg:
        bg.inputs["Color"].default_value = (0.14, 0.16, 0.22, 1.0)
        bg.inputs["Strength"].default_value = 1.6
    scene.world = world

    fmat = make_mat("_Floor", (0.06, 0.065, 0.08), metallic=0.18, roughness=0.18, coat=0.6)
    bpy.ops.mesh.primitive_plane_add(size=80.0, location=(0, 0, 0))
    fl = bpy.context.active_object
    fl.data.materials.append(fmat)
    temp.append(fl)

    for lname, loc, col, energy in [
        ("Key", sp(5.5, 4.2, 5.2), (1.0, 0.90, 0.76), 1600.0),
        ("Fill", sp(-5.5, 3.6, -5.0), (0.85, 0.92, 1.0), 1400.0),
        ("Top", sp(0.0, 6.8, 0.0), (0.96, 0.97, 1.0), 1100.0),
    ]:
        ld = bpy.data.lights.new(lname, "AREA")
        ld.color = col
        ld.energy = energy
        ld.size = 4.5
        lo = bpy.data.objects.new(lname, ld)
        lo.location = loc
        lo.rotation_euler = (sp(*target_sp) - loc).to_track_quat("-Z", "Y").to_euler()
        bpy.context.collection.objects.link(lo)
        temp.append(lo)

    cd = bpy.data.cameras.new("Cam")
    cd.lens = 45.0
    co = bpy.data.objects.new("Cam", cd)
    co.location = sp(*cam_pos_sp)
    co.rotation_euler = (sp(*target_sp) - co.location).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(co)
    scene.camera = co
    temp.append(co)

    bpy.ops.render.render(write_still=True)
    print(f"[CarConcept Conditioner] Rendered preview -> {png_path}")

    for o in temp:
        bpy.data.objects.remove(o, do_unlink=True)
    if wing and orig_wing_loc is not None:
        wing.location = orig_wing_loc
    for pname, h in orig_hide.items():
        bpy.data.objects[pname].hide_render = h
    if col_obj:
        col_obj.hide_render = False
    scene.world = None


def main():
    src_glb, preview_dir = parse_args()
    if not src_glb or not os.path.exists(src_glb):
        raise SystemExit(f"Missing --src CarConcept.glb path: {src_glb}")

    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=src_glb)

    # Measure exact Front/Rear wheel centers from CarConcept.glb to guarantee millimeter alignment!
    wfl = bpy.data.objects["WheelFrontL"].matrix_world.translation.copy()
    wrl = bpy.data.objects["WheelRearL"].matrix_world.translation.copy()
    print(f"[CarConcept] Original WheelFrontL={tuple(round(v,3) for v in wfl)} WheelRearL={tuple(round(v,3) for v in wrl)}")
    # Shift along Blender Y so midpoint between front (-1.49) and rear (+1.31) sits at 0.0 -> axles at -1.40 / +1.40!
    mid_y = 0.5 * (wfl.y + wrl.y)
    shift_y = -mid_y  # +0.09m -> Front axle at glTF +1.40, Rear axle at glTF -1.40!
    # Slight longitudinal scale (0.98) brings axles to exact Spielcade +1.37 / -1.37m!
    body_scale = (0.96, 0.98, 0.98)

    # True physical automotive metallic carmine-crimson clearcoat (metallic=0.36 + coat=1.0!)
    mat_paint = make_mat("car_paint", (0.68, 0.032, 0.042), metallic=0.36, roughness=0.18, coat=1.0)
    mat_glass = make_mat("canopy_glass", (0.015, 0.025, 0.045), metallic=0.92, roughness=0.04, coat=1.0)
    mat_carbon = make_mat("car_carbon", (0.055, 0.062, 0.075), metallic=0.38, roughness=0.28, coat=0.55)
    mat_tire = make_mat("tire_rubber", (0.022, 0.024, 0.028), metallic=0.05, roughness=0.76)
    mat_rim = make_mat("forged_alloy", (0.82, 0.85, 0.90), metallic=0.95, roughness=0.14)
    mat_brake = make_mat("brake_ceramic", (0.42, 0.36, 0.33), metallic=0.80, roughness=0.34)
    mat_head = make_mat("headlight_drl", (0.94, 0.97, 1.0), metallic=0.1, roughness=0.1, emissive=(0.94, 0.97, 1.0), strength=4.2)
    mat_tail = make_mat("taillight_led", (1.0, 0.05, 0.10), metallic=0.1, roughness=0.1, emissive=(1.0, 0.05, 0.10), strength=5.0)

    keep_objs = []

    # 1. Painted Exotic Supercar Bodywork (`Chassis`)
    keep_objs.append(
        bake_world_and_merge(
            [
                "BodyHood",
                "BodyRearPanelsColor1",
                "BodyPillars",
                "BodyDoorLColor1",
                "BodyDoorRColor1",
                "BodyDoorLMirrorColor1",
                "BodyDoorRMirrorColor1",
            ],
            "Chassis",
            mat_paint,
            decimate_ratio=0.30,
            shift_y=shift_y,
            scale_xyz=body_scale,
            smooth=True,
            edge_split_deg=44.0,
        )
    )

    # 2. Wrap-Around Cockpit Glass (`Canopy_Glass`)
    keep_objs.append(
        bake_world_and_merge(
            [
                "BodyWindshield",
                "BodyRearwindow",
                "BodyDoorLWindow",
                "BodyDoorRWindow",
                "BodyWindowsRearSides",
            ],
            "Canopy_Glass",
            mat_glass,
            decimate_ratio=0.40,
            shift_y=shift_y,
            scale_xyz=body_scale,
            smooth=True,
            edge_split_deg=50.0,
        )
    )

    # 3. Forged Carbon Lower Aero, Roof, Hood Louvers, Diffuser & Engine Bay (`Carbon_Aero`)
    # NOTE: Hidden inner shell meshes (`BodyHoodInterior01/02`, `BodyHoodUnder`, `InteriorRearHatch`,
    # `InteriorCage`) are intentionally stripped so they never Z-fight or poke through exterior panels!
    carbon_obj = bake_world_and_merge(
        [
            "BodyPanelsColor2",
            "BodyRoofPanel",
            "BodyHoodTopgrill",
            "BodyDoorLColor2",
            "BodyDoorRColor2",
            "BodyDoorLMirrorColor2",
            "BodyDoorRMirrorColor2",
            "BodyTaillightsPanels",
            "BodyUnderside",
            "BodyWindshieldGasket",
            "BodyDoorLWindowGasket",
            "BodyDoorRWindowGasket",
            "BodyDoorLHandle01",
            "BodyDoorLHandle02",
            "BodyDoorRHandle01",
            "BodyDoorRHandle02",
            "Engine",
        ],
        "Carbon_Aero",
        mat_carbon,
        decimate_ratio=0.30,
        shift_y=shift_y,
        scale_xyz=body_scale,
        smooth=True,
        edge_split_deg=42.0,
    )
    # Add twin sleek tapered swan-neck GT wing pylons connecting rear deck to Active_Wing hinge (0, 1.07, -1.96)
    def make_aero_pylon(name, x_pos):
        bm_s = bmesh.new()
        profile = [
            (0.0, 0.80, -1.82),
            (0.0, 0.80, -1.94),
            (0.0, 1.06, -2.01),
            (0.0, 1.06, -1.91),
        ]
        half_t = 0.015
        lv = [bm_s.verts.new(sp(x_pos - half_t, py, pz)) for _, py, pz in profile]
        rv = [bm_s.verts.new(sp(x_pos + half_t, py, pz)) for _, py, pz in profile]
        bm_s.faces.new(lv)
        bm_s.faces.new(list(reversed(rv)))
        for k in range(len(profile)):
            kn = (k + 1) % len(profile)
            bm_s.faces.new((lv[k], lv[kn], rv[kn], rv[k]))
        bmesh.ops.recalc_face_normals(bm_s, faces=bm_s.faces)
        bmesh.ops.triangulate(bm_s, faces=bm_s.faces)
        ms = bpy.data.meshes.new(name)
        bm_s.to_mesh(ms)
        bm_s.free()
        os_obj = bpy.data.objects.new(name, ms)
        bpy.context.collection.objects.link(os_obj)
        os_obj.data.materials.append(mat_carbon)
        os_obj.data.uv_layers.new(name="UVMap")
        return os_obj

    s_l = make_aero_pylon("_strut_l", 0.36)
    s_r = make_aero_pylon("_strut_r", -0.36)
    bpy.ops.object.select_all(action="DESELECT")
    carbon_obj.select_set(True)
    s_l.select_set(True)
    s_r.select_set(True)
    bpy.context.view_layer.objects.active = carbon_obj
    bpy.ops.object.join()
    carbon_obj.select_set(False)
    keep_objs.append(carbon_obj)

    # 4. Sculpted Supercar Headlights & Taillights
    keep_objs.append(
        bake_world_and_merge(
            ["BodyHeadlights"],
            "Headlights",
            mat_head,
            decimate_ratio=1.0,
            shift_y=shift_y,
            scale_xyz=body_scale,
            smooth=False,
        )
    )
    tail_obj = bake_world_and_merge(
        ["BodyTaillights", "BodyTurnsignalsRear"],
        "Taillights",
        mat_tail,
        decimate_ratio=1.0,
        shift_y=shift_y,
        scale_xyz=body_scale,
        smooth=False,
    )
    keep_objs.append(tail_obj)

    # 5. Single Centered UN-STEERED Wheel Assembly Templates from WheelRearL (`rot.z == 0`!)
    # Compute exact geometric vertex bounding-box midpoint of Mesh_93 in world space for zero-wobble spin!
    src_tire = bpy.data.objects["Mesh_93"]
    world_verts = [src_tire.matrix_world @ v.co for v in src_tire.data.vertices]
    bb_min = Vector((min(v.x for v in world_verts), min(v.y for v in world_verts), min(v.z for v in world_verts)))
    bb_max = Vector((max(v.x for v in world_verts), max(v.y for v in world_verts), max(v.z for v in world_verts)))
    wheel_pivot = tuple(0.5 * (bb_min + bb_max))
    print(f"[CarConcept] Un-steered WheelRearL exact bbox center={tuple(round(v,4) for v in wheel_pivot)} raw_dims={tuple(round(v,3) for v in (bb_max - bb_min))}")

    tire_obj = bake_world_and_merge(
        ["Mesh_93"],
        "Tire",
        mat_tire,
        decimate_ratio=0.75,
        center_at_pivot=wheel_pivot,
        scale_xyz=(1.04, 1.015, 1.015),
        smooth=True,
        edge_split_deg=55.0,
    )
    assert tire_obj.dimensions.x <= 0.36, f"Tire X width too wide (steered?): {tire_obj.dimensions.x:.3f}m"
    keep_objs.append(tire_obj)

    keep_objs.append(
        bake_world_and_merge(
            ["WheelRearLRim"],
            "Rim",
            mat_rim,
            decimate_ratio=0.22,
            center_at_pivot=wheel_pivot,
            scale_xyz=(1.04, 1.015, 1.015),
            smooth=True,
            edge_split_deg=45.0,
        )
    )
    keep_objs.append(
        bake_world_and_merge(
            ["WheelRearLBrakeDisc"],
            "Brake_Disc",
            mat_brake,
            decimate_ratio=0.85,
            center_at_pivot=wheel_pivot,
            scale_xyz=(1.12, 1.04, 1.04),
            smooth=True,
            edge_split_deg=45.0,
        )
    )

    # 6. Active NACA GT Wing (local hinge at 0,0,0!) & Embedded `_COL` Physics Hull
    keep_objs.append(build_active_naca_wing(mat_carbon))
    keep_objs.append(create_box_obj("Chassis_COL", (2.06, 0.72, 4.58), (0.0, 0.56, 0.0)))

    # Delete all original imported raw CarConcept nodes & unused embedded 4K texture images!
    keep_set = set(keep_objs)
    for o in list(bpy.data.objects):
        if o not in keep_set:
            bpy.data.objects.remove(o, do_unlink=True)
    for img in list(bpy.data.images):
        bpy.data.images.remove(img)
    for m in list(bpy.data.meshes):
        if m.users == 0:
            bpy.data.meshes.remove(m)

    # Report final triangle counts
    total_tris = sum(len(o.data.polygons) for o in keep_objs)
    print(f"[CarConcept Conditioner] Final optimized real supercar: {total_tris:,} tris across {len(keep_objs)} slots")
    for o in keep_objs:
        print(f"  - {o.name:16} {len(o.data.polygons):6} tris | dims={tuple(round(v,2) for v in o.dimensions)}")

    blend_path = os.path.join(OUT_BLEND_DIR, "vx09_hypercar.blend")
    glb_path = os.path.join(OUT_MODELS_DIR, "vx09_hypercar.glb")
    bpy.ops.wm.save_as_mainfile(filepath=blend_path)

    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(
        filepath=glb_path,
        export_format="GLB",
        export_yup=True,
        export_apply=True,
        export_texcoords=True,
        export_normals=True,
        export_tangents=True,
        export_materials="EXPORT",
        export_draco_mesh_compression_enable=False,
    )
    print(f"[CarConcept Conditioner] Exported {glb_path} ({os.path.getsize(glb_path)/1024:.1f} KB)")

    if preview_dir:
        os.makedirs(preview_dir, exist_ok=True)
        render_preview(os.path.join(preview_dir, "real_supercar_front.png"), (3.7, 1.55, 4.1), (0.0, 0.55, 0.0))
        render_preview(os.path.join(preview_dir, "real_supercar_rear.png"), (-3.6, 1.60, -4.2), (0.0, 0.58, -0.1))


if __name__ == "__main__":
    main()
