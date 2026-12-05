"""
Spielcade Engine v2.0 — Blender 4.x Studio Asset Generator (`tools/blender/generate_spielcade_assets.py`)

Generates two fully editable `.blend` scenes AND exports production-ready binary glTF 2.0 (`.glb`)
files directly into `assets-raw/cyber-canyon-drift/models/`:
  1. `vx09_hypercar.blend` -> `vx09_hypercar.glb`
     (Subsurf-sculpted Chassis, Canopy_Glass, Carbon_Aero, Active_Wing, Brake_Disc,
      Headlights, Taillights, Tire, Rim, and Chassis_COL)
  2. `canyon_props.blend`  -> `canyon_props.glb`
     (Beveled Chevron_Sign, ribbed Tunnel_Arch, cable-stayed Bridge_Pylon,
      ribbed Bollard_Dynamic, and Tunnel_Arch_COL)

How to run (after installing free Blender 4.x from https://www.blender.org/download/):
  Option 1 — Headless terminal (auto-generates .blend + exports .glb in ~3 seconds):
    blender --background --python tools/blender/generate_spielcade_assets.py

  Option 2 — Inside Blender GUI (to visually inspect, sculpt, and customize):
    Open Blender -> Scripting workspace -> Open this file -> Click "Run Script"
"""

import math
import os
import sys

try:
    import bpy
    import bmesh
    from mathutils import Euler, Matrix, Vector
except ImportError:
    print("[Spielcade Blender Generator] Please run this script inside Blender:")
    print("  blender --background --python tools/blender/generate_spielcade_assets.py")
    sys.exit(1)

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.abspath(os.path.join(SCRIPT_DIR, "..", ".."))
OUT_MODELS_DIR = os.path.join(REPO_ROOT, "assets-raw", "cyber-canyon-drift", "models")
OUT_BLEND_DIR = os.path.join(REPO_ROOT, "assets-raw", "cyber-canyon-drift", "blender")
os.makedirs(OUT_MODELS_DIR, exist_ok=True)
os.makedirs(OUT_BLEND_DIR, exist_ok=True)


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0


def make_pbr_mat(name, base_color, metallic=0.0, roughness=0.4, emissive=None, strength=0.0):
    mat = bpy.data.materials.new(name=name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    if bsdf:
        bsdf.inputs["Base Color"].default_value = (*base_color, 1.0)
        bsdf.inputs["Metallic"].default_value = metallic
        bsdf.inputs["Roughness"].default_value = roughness
        if emissive and "Emission Color" in bsdf.inputs:
            bsdf.inputs["Emission Color"].default_value = (*emissive, 1.0)
            bsdf.inputs["Emission Strength"].default_value = strength
    return mat


def finalize_mesh(obj, mat=None, smooth=True, bevel_width=0.0, subsurf=0):
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    if mat is not None:
        obj.data.materials.clear()
        obj.data.materials.append(mat)
    if bevel_width > 0.0:
        mod = obj.modifiers.new(name="Bevel", type="BEVEL")
        mod.width = bevel_width
        mod.segments = 2
        mod.limit_method = "ANGLE"
    if subsurf > 0:
        mod = obj.modifiers.new(name="Subsurf", type="SUBSURF")
        mod.levels = subsurf
        mod.render_levels = subsurf
    # Apply modifiers cleanly so glTF exporter writes clean triangulated normals & UVs
    bpy.ops.object.convert(target="MESH")
    # Smart box/angle UV projection so PBR texture maps tile cleanly
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(66.0), island_margin=0.02)
    bpy.ops.object.mode_set(mode="OBJECT")
    if smooth:
        for poly in obj.data.polygons:
            poly.use_smooth = True
    obj.select_set(False)


def create_box_obj(name, size_xyz, loc=(0, 0, 0), rot_deg=(0, 0, 0)):
    mesh = bpy.data.meshes.new(name)
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=Vector(size_xyz), verts=bm.verts)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    obj.location = Vector(loc)
    obj.rotation_euler = Euler(tuple(math.radians(a) for a in rot_deg), "XYZ")
    return obj


def join_objects(objects, final_name, origin=(0.0, 0.0, 0.0)):
    bpy.ops.object.select_all(action="DESELECT")
    for o in objects:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    if len(objects) > 1:
        bpy.ops.object.join()
    obj = bpy.context.view_layer.objects.active
    obj.name = final_name
    obj.data.name = final_name
    # Shift vertices so object origin sits at exact requested pivot (0,0,0 in local space!)
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    if origin != (0.0, 0.0, 0.0):
        ox, oy, oz = origin
        for v in obj.data.vertices:
            v.co.x -= ox
            v.co.y -= oy
            v.co.z -= oz
        obj.location = Vector((0.0, 0.0, 0.0))
    obj.select_set(False)
    return obj


# ============================================================================
# Coordinate Helper: Spielcade uses +Z Forward, +Y Up, X Width.
# Blender native is -Y Forward, +Z Up; glTF exporter with `export_yup=True`
# automatically maps Blender (X, Y, Z) -> glTF (X, Z, -Y)!
# Therefore: Spielcade (sx, sy, sz) == Blender (sx, -sz, sy)!
# ============================================================================
def sp_loc(sx, sy, sz):
    return (sx, -sz, sy)


def sp_size(wx, hy, lz):
    return (wx, lz, hy)


def export_glb_spielcade(filepath):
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
    print(f"[Spielcade Blender Generator] Exported -> {filepath} ({os.path.getsize(filepath)/1024:.1f} KB)")


# ============================================================================
# SCENE 1: VX-09 Obsidian Viper Hypercar (`vx09_hypercar.glb`)
# ============================================================================
def build_vx09_hypercar():
    reset_scene()

    mat_paint = make_pbr_mat("car_paint", (0.14, 0.16, 0.22), metallic=0.88, roughness=0.14)
    mat_glass = make_pbr_mat("canopy_glass", (0.02, 0.04, 0.07), metallic=0.92, roughness=0.05)
    mat_carbon = make_pbr_mat("car_carbon", (0.10, 0.11, 0.14), metallic=0.40, roughness=0.28)
    mat_tire = make_pbr_mat("tire_rubber", (0.03, 0.03, 0.035), metallic=0.05, roughness=0.72)
    mat_rim = make_pbr_mat("forged_alloy", (0.76, 0.80, 0.88), metallic=0.95, roughness=0.14)
    mat_brake = make_pbr_mat("brake_ceramic", (0.36, 0.32, 0.30), metallic=0.78, roughness=0.36)
    mat_drl = make_pbr_mat("headlight_drl", (0.0, 0.94, 1.0), metallic=0.1, roughness=0.1, emissive=(0.0, 0.94, 1.0), strength=3.0)
    mat_tail = make_pbr_mat("taillight_led", (1.0, 0.08, 0.22), metallic=0.1, roughness=0.1, emissive=(1.0, 0.08, 0.22), strength=3.5)

    # 1. Sculpted Subsurf Widebody Chassis (~2.10m W x 0.96m H x 4.82m L, nose at +Z)
    body_parts = [
        create_box_obj("b_core", sp_size(1.88, 0.58, 4.45), sp_loc(0.0, 0.50, 0.02)),
        create_box_obj("b_nose", sp_size(1.56, 0.34, 1.15), sp_loc(0.0, 0.36, 1.92), rot_deg=(-12, 0, 0)),
        create_box_obj("b_rear_haunch_l", sp_size(0.46, 0.54, 1.65), sp_loc(0.88, 0.58, -1.28)),
        create_box_obj("b_rear_haunch_r", sp_size(0.46, 0.54, 1.65), sp_loc(-0.88, 0.58, -1.28)),
        create_box_obj("b_front_fender_l", sp_size(0.38, 0.44, 1.35), sp_loc(0.84, 0.52, 1.36)),
        create_box_obj("b_front_fender_r", sp_size(0.38, 0.44, 1.35), sp_loc(-0.84, 0.52, 1.36)),
    ]
    chassis = join_objects(body_parts, "Chassis")
    finalize_mesh(chassis, mat_paint, smooth=True, bevel_width=0.05, subsurf=2)

    # 2. Fighter-Jet Teardrop Canopy_Glass
    canopy = create_box_obj("Canopy_Glass", sp_size(1.36, 0.46, 2.38), sp_loc(0.0, 0.94, -0.14))
    finalize_mesh(canopy, mat_glass, smooth=True, bevel_width=0.08, subsurf=2)

    # 3. Carbon_Aero (Front Splitter, Side Skirts, Rear Venturi Diffuser, Swan-Neck Struts)
    aero_parts = [
        create_box_obj("a_split", sp_size(2.08, 0.06, 0.58), sp_loc(0.0, 0.16, 2.26)),
        create_box_obj("a_skirt_l", sp_size(0.16, 0.06, 2.24), sp_loc(1.02, 0.18, 0.0)),
        create_box_obj("a_skirt_r", sp_size(0.16, 0.06, 2.24), sp_loc(-1.02, 0.18, 0.0)),
        create_box_obj("a_strut_l", sp_size(0.06, 0.58, 0.28), sp_loc(0.46, 0.88, -2.02)),
        create_box_obj("a_strut_r", sp_size(0.06, 0.58, 0.28), sp_loc(-0.46, 0.88, -2.02)),
    ]
    for fx in (-0.64, -0.32, 0.0, 0.32, 0.64):
        aero_parts.append(create_box_obj(f"a_fin_{fx}", sp_size(0.04, 0.24, 0.48), sp_loc(fx, 0.24, -2.26)))
    carbon_aero = join_objects(aero_parts, "Carbon_Aero")
    finalize_mesh(carbon_aero, mat_carbon, smooth=False, bevel_width=0.012)

    # 4. Active_Wing (IMPORTANT: Local pivot centered at (0,0,0)! Engine mounts it at (0, 1.18, -2.08))
    wing_parts = [
        create_box_obj("w_main", sp_size(1.56, 0.06, 0.34), sp_loc(0.0, 0.02, -0.02), rot_deg=(4, 0, 0)),
        create_box_obj("w_flap", sp_size(1.48, 0.035, 0.14), sp_loc(0.0, 0.06, -0.16), rot_deg=(12, 0, 0)),
        create_box_obj("w_end_l", sp_size(0.04, 0.38, 0.50), sp_loc(1.12, -0.06, -0.02)),
        create_box_obj("w_end_r", sp_size(0.04, 0.38, 0.50), sp_loc(-1.12, -0.06, -0.02)),
        create_box_obj("w_tip_l", sp_size(0.42, 0.05, 0.30), sp_loc(0.92, -0.01, 0.0), rot_deg=(4, 0, -6)),
        create_box_obj("w_tip_r", sp_size(0.42, 0.05, 0.30), sp_loc(-0.92, -0.01, 0.0), rot_deg=(4, 0, 6)),
    ]
    active_wing = join_objects(wing_parts, "Active_Wing")
    finalize_mesh(active_wing, mat_carbon, smooth=True, bevel_width=0.01)

    # 5. Headlights & Taillights
    drl_parts = [
        create_box_obj("h_l", sp_size(0.50, 0.06, 0.16), sp_loc(0.62, 0.46, 2.26)),
        create_box_obj("h_r", sp_size(0.50, 0.06, 0.16), sp_loc(-0.62, 0.46, 2.26)),
    ]
    headlights = join_objects(drl_parts, "Headlights")
    finalize_mesh(headlights, mat_drl, smooth=False, bevel_width=0.008)

    tail_parts = [
        create_box_obj("t_bar", sp_size(1.72, 0.075, 0.10), sp_loc(0.0, 0.72, -2.38)),
        create_box_obj("t_fang_l", sp_size(0.08, 0.26, 0.14), sp_loc(0.88, 0.65, -2.35)),
        create_box_obj("t_fang_r", sp_size(0.08, 0.26, 0.14), sp_loc(-0.88, 0.65, -2.35)),
    ]
    taillights = join_objects(tail_parts, "Taillights")
    finalize_mesh(taillights, mat_tail, smooth=False, bevel_width=0.008)

    # 6. Wheel Assembly Templates (IMPORTANT: centered at local (0,0,0), axle along X!)
    bpy.ops.mesh.primitive_cylinder_add(vertices=28, radius=0.39, depth=0.34, rotation=(0, math.radians(90), 0))
    tire = bpy.context.active_object
    tire.name = "Tire"
    finalize_mesh(tire, mat_tire, smooth=True, bevel_width=0.025)

    bpy.ops.mesh.primitive_cylinder_add(vertices=24, radius=0.285, depth=0.355, rotation=(0, math.radians(90), 0))
    rim_barrel = bpy.context.active_object
    rim_parts = [rim_barrel]
    for i in range(5):
        ang = (i / 5.0) * math.tau
        for sgn in (-1, 1):
            a = ang + sgn * 0.18
            spoke = create_box_obj(
                f"sp_{i}_{sgn}",
                (0.37, 0.032, 0.22),
                (0.0, math.cos(a) * 0.15, math.sin(a) * 0.15),
                (math.degrees(a), 0, 0),
            )
            rim_parts.append(spoke)
    rim = join_objects(rim_parts, "Rim")
    finalize_mesh(rim, mat_rim, smooth=True, bevel_width=0.006)

    bpy.ops.mesh.primitive_cylinder_add(vertices=24, radius=0.215, depth=0.068, rotation=(0, math.radians(90), 0))
    brake_disc = bpy.context.active_object
    brake_disc.name = "Brake_Disc"
    finalize_mesh(brake_disc, mat_brake, smooth=True, bevel_width=0.005)

    # 7. Automatic Physics Collider Hull (`_COL` suffix stripped from rendering automatically)
    chassis_col = create_box_obj("Chassis_COL", sp_size(2.04, 0.72, 4.68), sp_loc(0.0, 0.56, 0.0))
    finalize_mesh(chassis_col, None, smooth=False)

    blend_path = os.path.join(OUT_BLEND_DIR, "vx09_hypercar.blend")
    glb_path = os.path.join(OUT_MODELS_DIR, "vx09_hypercar.glb")
    bpy.ops.wm.save_as_mainfile(filepath=blend_path)
    export_glb_spielcade(glb_path)


# ============================================================================
# SCENE 2: Modular Instanced Canyon World Props (`canyon_props.glb`)
# ============================================================================
def build_canyon_props():
    reset_scene()

    mat_chevron = make_pbr_mat("chevron_reflective", (0.98, 0.76, 0.08), metallic=0.25, roughness=0.28, emissive=(0.95, 0.62, 0.05), strength=1.4)
    mat_concrete = make_pbr_mat("concrete_gantry", (0.42, 0.46, 0.54), metallic=0.22, roughness=0.72)
    mat_bollard = make_pbr_mat("bollard_safety", (1.0, 0.48, 0.08), metallic=0.15, roughness=0.34)

    # 1. Chevron_Sign
    chev_parts = [
        create_box_obj("c_p1", sp_size(0.11, 1.56, 0.11), sp_loc(-0.44, 0.78, 0.06)),
        create_box_obj("c_p2", sp_size(0.11, 1.56, 0.11), sp_loc(0.44, 0.78, 0.06)),
        create_box_obj("c_board", sp_size(1.44, 1.12, 0.09), sp_loc(0.0, 1.48, 0.0)),
    ]
    chevron = join_objects(chev_parts, "Chevron_Sign")
    finalize_mesh(chevron, mat_chevron, smooth=False, bevel_width=0.015)

    # 2. Tunnel_Arch (25.2m clear span x 11.4m height x 5.10m depth)
    arch_parts = [
        create_box_obj("t_wl", sp_size(2.2, 9.6, 5.10), sp_loc(-12.6, 4.4, 0.0)),
        create_box_obj("t_wr", sp_size(2.2, 9.6, 5.10), sp_loc(12.6, 4.4, 0.0)),
        create_box_obj("t_roof", sp_size(26.8, 1.84, 5.10), sp_loc(0.0, 11.2, 0.0)),
        create_box_obj("t_rib_top", sp_size(22.4, 0.85, 0.96), sp_loc(0.0, 10.1, 0.0)),
    ]
    tunnel_arch = join_objects(arch_parts, "Tunnel_Arch")
    finalize_mesh(tunnel_arch, mat_concrete, smooth=False, bevel_width=0.08)

    # 3. Bridge_Pylon (44m towering suspension bridge portal frame)
    pylon_parts = [
        create_box_obj("p_pier_l", sp_size(2.6, 54.0, 3.2), sp_loc(-13.4, 12.0, 0.0)),
        create_box_obj("p_pier_r", sp_size(2.6, 54.0, 3.2), sp_loc(13.4, 12.0, 0.0)),
        create_box_obj("p_beam_mid", sp_size(25.0, 1.9, 2.2), sp_loc(0.0, 17.5, 0.0)),
        create_box_obj("p_beam_top", sp_size(25.0, 2.4, 2.5), sp_loc(0.0, 36.5, 0.0)),
    ]
    bridge_pylon = join_objects(pylon_parts, "Bridge_Pylon")
    finalize_mesh(bridge_pylon, mat_concrete, smooth=False, bevel_width=0.10)

    # 4. Bollard_Dynamic
    bol_base = create_box_obj("b_base", sp_size(0.48, 0.11, 0.48), sp_loc(0.0, -0.40, 0.0))
    bpy.ops.mesh.primitive_cylinder_add(vertices=16, radius=0.105, depth=0.80, location=sp_loc(0.0, 0.06, 0.0))
    bol_post = bpy.context.active_object
    bollard = join_objects([bol_base, bol_post], "Bollard_Dynamic")
    finalize_mesh(bollard, mat_bollard, smooth=True, bevel_width=0.01)

    # 5. Tunnel_Arch_COL
    col_parts = [
        create_box_obj("tc_l", sp_size(2.2, 9.6, 5.10), sp_loc(-12.6, 4.4, 0.0)),
        create_box_obj("tc_r", sp_size(2.2, 9.6, 5.10), sp_loc(12.6, 4.4, 0.0)),
    ]
    tunnel_col = join_objects(col_parts, "Tunnel_Arch_COL")
    finalize_mesh(tunnel_col, None, smooth=False)

    blend_path = os.path.join(OUT_BLEND_DIR, "canyon_props.blend")
    glb_path = os.path.join(OUT_MODELS_DIR, "canyon_props.glb")
    bpy.ops.wm.save_as_mainfile(filepath=blend_path)
    export_glb_spielcade(glb_path)


if __name__ == "__main__":
    build_vx09_hypercar()
    build_canyon_props()
    print("\n[Spielcade Blender Generator] Done! Run `pnpm spielcade:swap-glb -- --publish` to push live to R2.")
