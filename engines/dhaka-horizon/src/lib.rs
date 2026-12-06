//! Dhaka Horizon — Spielcade Engine v3.0 Open-World Sandbox (Phase 1, Day 6: Road Geometry & Colliders)
//!
//! Wires `spielcade-world` (`hecs` ECS + `128m × 128m` 3-Ring `ChunkStreamer` + 2/3/4-Way `RoadGraph`
//! + `road_geometry` Visuals & Multi-Material Ring-0 Colliders + 24h Clock & Weather) +
//! `spielcade-physics` (Dynamic Ring-0 Rapier3D Road/Curb/Building Colliders + 120 Hz `VehicleRig`) +
//! `spielcade-engine` (Growable GPU Instancing, Dhaka Road/Curb PBR Shaders, Alpha Glass, CSM, IBL).

use std::cell::RefCell;
use std::rc::Rc;

use glam::{Mat4, Quat, Vec3};
use spielcade_abi::InputState;
use spielcade_engine::{
    load_glb_scene,
    mesh::{build_cylinder, build_monolith_box, MeshData, PbrVertex},
    Camera, DynamicLight, EnvironmentState, FramePacer, InstanceRaw, MaterialTextureSlot,
    MaterialUniforms, PbrRenderer,
};
use spielcade_physics::{
    CharacterConfig, CharacterControllerRig, PhysicsWorld, SurfaceMaterial, VehicleConfig,
    VehicleRig, PHYSICS_FIXED_DT,
};
use spielcade_world::{
    build_chunk_road_physics, build_chunk_road_visuals_for_biome, chunk_building_colliders,
    execute_interaction, find_nearest_interactable, BirdComp, CameraRigInput, ChunkCoord,
    ChunkStreamer, ChunkStreamingDelta, CinemaCameraRig, CrowdManager, DhakaDistrict,
    InstancedMeshRef, MeshClass, OpenWorldEcs, PlayerMode, RoadGraph, RoadSurfaceKind,
    SignalPhase, TrafficManager, TrafficSignalComp, Transform, VehicleComp, CHUNK_SIZE_M,
    ENTER_VEHICLE_RADIUS_M, FOOTPATH_TOP_Y, ROAD_ASPHALT_Y, TARGET_CROWD_COUNT,
    TARGET_TRAFFIC_COUNT,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

struct DhakaHorizonApp {
    renderer: PbrRenderer,
    camera: Camera,
    pacer: FramePacer,
    input: InputState,
    world: OpenWorldEcs,
    chunk_streamer: ChunkStreamer,
    road_graph: RoadGraph,
    traffic: TrafficManager,
    crowd: CrowdManager,
    physics: PhysicsWorld,
    player_rig: VehicleRig,
    character_rig: CharacterControllerRig,
    player_car_entity: hecs::Entity,

    // GPU Material & Instanced Batch handles (strictly <= 60 draw calls across all 8 seamless biomes!)
    mat_ground: usize,
    mat_urban_ground: usize,
    _mat_ocean_sea: usize,
    mat_asphalt: usize,
    mat_footpath: usize,
    mat_building: usize,
    mat_world_buildings: usize,
    mat_street_life: usize,
    mat_parks: usize,
    mat_cockpit: usize,
    mat_vehicles: usize,
    mat_citizens: usize,
    mat_foliage: usize,
    mat_nature_solid: usize,
    mat_mountain: usize,
    mat_sky_bird: usize,
    mat_banner: usize,
    mat_car_paint: usize,
    mat_car_carbon: usize,
    // Hot-swappable Blender 5.3 `.glb` mesh slots (Hypercar + Cockpit/Driver + Buildings + Street-Life + Parks)
    mesh_car_chassis: usize,
    mesh_car_glass: usize,
    mesh_car_carbon: usize,
    mesh_car_wing: usize,
    mesh_car_headlights: usize,
    mesh_car_taillights: usize,
    mesh_car_tire: usize,
    mesh_car_rim: usize,
    mesh_cockpit: usize,
    mesh_steering_wheel: usize,
    mesh_driver_body: usize,
    mesh_driver_hands: usize,
    mesh_player_torso: usize,
    mesh_player_arm_l: usize,
    mesh_player_arm_r: usize,
    mesh_player_leg_l: usize,
    mesh_player_leg_r: usize,
    mesh_apartment: usize,
    mesh_mall: usize,
    mesh_mall_glass: usize,
    mesh_shop_large: usize,
    mesh_shop_small: usize,
    mesh_police_station: usize,
    mesh_clock_tower: usize,
    mesh_town_skyscraper: usize,
    mesh_town_midrise: usize,
    mesh_market_arcade: usize,
    mesh_heritage_mosque: usize,
    mesh_village_tin_bari: usize,
    mesh_village_cottage: usize,
    mesh_field_farmhouse: usize,
    mesh_beach_cabana: usize,
    mesh_pan_stall: usize,
    mesh_food_cart: usize,
    mesh_billboard: usize,
    mesh_banner: usize,
    mesh_bench: usize,
    mesh_signal_pole: usize,
    mesh_tree_krishnachura: usize,
    mesh_tree_banyan: usize,
    mesh_tree_palm: usize,
    mesh_tree_jungle_canopy: usize,
    mesh_bamboo_grove: usize,
    mesh_banana_shrub: usize,
    mesh_mountain_peak: usize,
    mesh_beach_boat: usize,
    mesh_sky_bird: usize,
    mesh_goalpost: usize,
    mesh_cricket_pitch: usize,
    mesh_park_wall: usize,
    mesh_park_gazebo: usize,
    mesh_boulevard_median: usize,
    mesh_utility_pole: usize,
    mesh_bus_shelter: usize,
    mesh_veh_cng: usize,
    mesh_veh_rickshaw: usize,
    mesh_veh_bus: usize,
    mesh_veh_police_suv: usize,
    mesh_veh_sedan: usize,
    mesh_veh_hatchback: usize,
    mesh_veh_bicycle: usize,
    mesh_veh_motorbike: usize,
    mesh_veh_microbus: usize,
    mesh_citizen_urban: usize,
    mesh_citizen_traditional: usize,
    mesh_citizen_vendor: usize,
    mesh_citizen_youth: usize,
    player_car_obj: usize,
    player_car_carbon_obj: usize,
    player_car_wing_obj: usize,
    player_car_head_obj: usize,
    player_car_tail_obj: usize,
    player_cockpit_obj: usize,
    player_wheel_obj: usize,
    player_driver_obj: usize,
    player_hands_obj: usize,
    player_torso_obj: usize,
    player_arm_l_obj: usize,
    player_arm_r_obj: usize,
    player_leg_l_obj: usize,
    player_leg_r_obj: usize,
    player_car_glass_obj: usize,
    player_tire_batch: usize,
    player_rim_batch: usize,
    camera_rig: CinemaCameraRig,
    cam_mode_label: &'static str,
    wheel_visual_steer_rad: f32,
    car_engine_running: bool,
    on_foot_pos: Vec3,
    on_foot_visual_y: f32,
    on_foot_yaw: f32,
    on_foot_walk_phase: f32,
    on_foot_speed_ms: f32,
    on_foot_air_blend: f32,
    trans_start_pos: Vec3,
    trans_target_pos: Vec3,
    trans_target_yaw: f32,
    hint_msg: &'static str,
    hint_timer: f32,
    nearby_prompt: &'static str,
    interact_cooldown_sec: f32,
    interactions_done: u32,
    nitro_pct: f32,
    exploration_score: f32,
    wing_pitch_rad: f32,
    last_car_pos: Vec3,
    park_ground_batch: usize,
    urban_ground_batch: usize,
    sea_water_batch: usize,
    road_arterial_batch: usize,
    road_street_batch: usize,
    road_hub_batch: usize,
    footpath_batch: usize,
    marking_batch: usize,
    apartment_batch: usize,
    mall_batch: usize,
    mall_glass_batch: usize,
    shop_large_batch: usize,
    shop_small_batch: usize,
    police_station_batch: usize,
    clock_tower_batch: usize,
    town_skyscraper_batch: usize,
    town_midrise_batch: usize,
    market_arcade_batch: usize,
    heritage_mosque_batch: usize,
    village_tin_bari_batch: usize,
    village_cottage_batch: usize,
    field_farmhouse_batch: usize,
    beach_cabana_batch: usize,
    tree_krishnachura_batch: usize,
    tree_banyan_batch: usize,
    tree_palm_batch: usize,
    tree_jungle_batch: usize,
    bamboo_grove_batch: usize,
    banana_shrub_batch: usize,
    mountain_peak_batch: usize,
    beach_boat_batch: usize,
    stall_batch: usize,
    food_cart_batch: usize,
    billboard_batch: usize,
    banner_batch: usize,
    bench_batch: usize,
    signal_pole_batch: usize,
    goalpost_batch: usize,
    cricket_pitch_batch: usize,
    park_wall_batch: usize,
    park_gazebo_batch: usize,
    boulevard_median_batch: usize,
    utility_pole_batch: usize,
    bus_shelter_batch: usize,
    veh_cng_batch: usize,
    veh_rickshaw_batch: usize,
    veh_bus_batch: usize,
    veh_police_suv_batch: usize,
    veh_sedan_batch: usize,
    veh_hatchback_batch: usize,
    veh_bicycle_batch: usize,
    veh_motorbike_batch: usize,
    veh_microbus_batch: usize,
    citizen_urban_batch: usize,
    citizen_traditional_batch: usize,
    citizen_vendor_batch: usize,
    citizen_youth_batch: usize,
    bird_batch: usize,
    bird_instances: Vec<InstanceRaw>,
    signal_instances: Vec<InstanceRaw>,
    parked_cng: (Vec<InstanceRaw>, u32),
    parked_rickshaw: (Vec<InstanceRaw>, u32),
    parked_bus: (Vec<InstanceRaw>, u32),
    parked_police: (Vec<InstanceRaw>, u32),
    parked_sedan: (Vec<InstanceRaw>, u32),
    parked_hatch: (Vec<InstanceRaw>, u32),
    traffic_upload_buf: Vec<InstanceRaw>,
    ring0_street_lights: Vec<(Vec3, [f32; 3], f32, f32)>,

    paused: bool,
    destroyed: bool,
    last_ts_ms: f64,
    last_telemetry_ms: f64,
    on_event: Option<js_sys::Function>,
}

thread_local! {
    static ACTIVE_SANDBOX: RefCell<Option<Rc<RefCell<DhakaHorizonApp>>>> = const { RefCell::new(None) };
}

fn now_ms() -> f64 {
    let global = js_sys::global();
    if let Ok(perf) = js_sys::Reflect::get(&global, &JsValue::from_str("performance")) {
        if let Some(p) = perf.dyn_ref::<web_sys::Performance>() {
            return p.now();
        }
    }
    js_sys::Date::now()
}

fn schedule_raf(cb: &Closure<dyn FnMut(f64)>) {
    let global = js_sys::global();
    if let Ok(raf) = js_sys::Reflect::get(&global, &JsValue::from_str("requestAnimationFrame")) {
        if let Some(raf_fn) = raf.dyn_ref::<js_sys::Function>() {
            let _ = raf_fn.call1(&global, cb.as_ref().unchecked_ref());
        }
    }
}

fn emit_event(cb: &Option<js_sys::Function>, event_type: &str, payload: JsValue) {
    if let Some(func) = cb {
        let _ = func.call2(&JsValue::NULL, &JsValue::from_str(event_type), &payload);
    }
}

fn build_unit_chunk_ground_mesh() -> MeshData {
    let h = CHUNK_SIZE_M * 0.5;
    let vertices = vec![
        PbrVertex::new([-h, 0.0, -h], [0.0, 1.0, 0.0], [0.0, 0.0], 1.0),
        PbrVertex::new([h, 0.0, -h], [0.0, 1.0, 0.0], [8.0, 0.0], 1.0),
        PbrVertex::new([h, 0.0, h], [0.0, 1.0, 0.0], [8.0, 8.0], 1.0),
        PbrVertex::new([-h, 0.0, h], [0.0, 1.0, 0.0], [0.0, 8.0], 1.0),
    ];
    let indices = vec![0, 3, 1, 1, 3, 2];
    let mut mesh = MeshData { vertices, indices };
    mesh.compute_tangents();
    mesh
}

/// Unit coastal Bay of Bengal ocean water sheet (`x in [-1, 1]`, `z in [0, 1]` extending seaward along `-Z`!).
/// `uv.y = 0.0` at `z = 0` (shallow turquoise beach shoreline with rolling white surf foam)
/// -> `uv.y = 1.0` at `z = -1` (deep shimmering ocean horizon).
fn build_unit_sea_water_mesh() -> MeshData {
    let y = 0.022;
    let vertices = vec![
        PbrVertex::new([-1.0, y, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0], 1.0),
        PbrVertex::new([1.0, y, 0.0], [0.0, 1.0, 0.0], [4.0, 0.0], 1.0),
        PbrVertex::new([1.0, y, -1.0], [0.0, 1.0, 0.0], [4.0, 1.0], 1.0),
        PbrVertex::new([-1.0, y, -1.0], [0.0, 1.0, 0.0], [0.0, 1.0], 1.0),
    ];
    let indices = vec![0, 1, 3, 1, 2, 3];
    let mut mesh = MeshData { vertices, indices };
    mesh.compute_tangents();
    mesh
}

/// Caps physical HDR backing buffer to `<= 1600x900` (~1.44M px) while preserving aspect ratio
/// so integrated GPUs and HiDPI Windows/macOS laptops maintain locked 60 FPS with crisp FXAA 3.11!
fn capped_backing_dimensions(width: u32, height: u32, dpr: f32) -> (u32, u32) {
    let d = dpr.clamp(1.0, 1.15);
    let mut pw = ((width as f32) * d).round().max(320.0);
    let mut ph = ((height as f32) * d).round().max(180.0);
    const MAX_PIXELS: f32 = 1_440_000.0; // 1600 x 900 crisp HD ceiling
    let px = pw * ph;
    if px > MAX_PIXELS {
        let scale = (MAX_PIXELS / px).sqrt();
        pw = (pw * scale).round().max(320.0);
        ph = (ph * scale).round().max(180.0);
    }
    (pw as u32, ph as u32)
}

/// Unit road arm extending along `+Z` from `z = 0` to `z = 1` with width `[-1, +1]` in X.
/// `road_kind`: `1.0` = 4-lane Arterial Boulevard (double yellow + white lane dashes), `0.0` = 2-lane Street.
fn build_unit_road_arm_mesh(road_kind: f32) -> MeshData {
    let y = ROAD_ASPHALT_Y;
    let mut vertices = vec![
        PbrVertex::new([-1.0, y, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0], 1.0),
        PbrVertex::new([1.0, y, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0], 1.0),
        PbrVertex::new([1.0, y, 1.0], [0.0, 1.0, 0.0], [1.0, 54.0], 1.0),
        PbrVertex::new([-1.0, y, 1.0], [0.0, 1.0, 0.0], [0.0, 54.0], 1.0),
    ];
    for v in &mut vertices {
        v.uv1_ao[1] = road_kind;
    }
    let mut m = MeshData {
        vertices,
        indices: vec![0, 3, 1, 1, 3, 2],
    };
    m.compute_tangents();
    m
}

/// Unit square intersection hub centered at `(0, 0)` spanning `[-1, +1]` in X & Z (`road_kind = 2.0`).
fn build_unit_road_hub_mesh() -> MeshData {
    let y = ROAD_ASPHALT_Y + 0.002;
    let mut vertices = vec![
        PbrVertex::new([-1.0, y, -1.0], [0.0, 1.0, 0.0], [0.0, 0.0], 1.0),
        PbrVertex::new([1.0, y, -1.0], [0.0, 1.0, 0.0], [2.0, 0.0], 1.0),
        PbrVertex::new([1.0, y, 1.0], [0.0, 1.0, 0.0], [2.0, 2.0], 1.0),
        PbrVertex::new([-1.0, y, 1.0], [0.0, 1.0, 0.0], [0.0, 2.0], 1.0),
    ];
    for v in &mut vertices {
        v.uv1_ao[1] = 2.0;
    }
    let mut m = MeshData {
        vertices,
        indices: vec![0, 3, 1, 1, 3, 2],
    };
    m.compute_tangents();
    m
}

/// Unit raised Dhaka footpath (`x in [0..1]`, `z in [0..1]`) featuring:
///   - Beveled drive-up curb face (`x = 0.0..0.07`, `y = 0.035..0.16`, `uv1_ao.y = 0.0` -> black/white curb!)
///   - Raised concrete walkway deck (`x = 0.07..1.0`, `y = 0.16`, `uv1_ao.y = 1.0` -> paving tiles!)
///   - Grounding back skirt (`x = 1.0`, `y = 0.16..0.0`)
fn build_unit_footpath_mesh() -> MeshData {
    let bevel_x = 0.07_f32;
    let curb_n = Vec3::new(-0.55, 0.835, 0.0).normalize().to_array();
    let mut v = Vec::with_capacity(12);
    let mut idx = Vec::with_capacity(18);

    // 1. Beveled curb ramp (road edge x = 0 -> curb top x = bevel_x)
    let mut c0 = PbrVertex::new([0.0, ROAD_ASPHALT_Y, 0.0], curb_n, [0.0, 0.0], 0.82);
    let mut c1 = PbrVertex::new([bevel_x, FOOTPATH_TOP_Y, 0.0], curb_n, [1.0, 0.0], 0.96);
    let mut c2 = PbrVertex::new([bevel_x, FOOTPATH_TOP_Y, 1.0], curb_n, [1.0, 48.0], 0.96);
    let mut c3 = PbrVertex::new([0.0, ROAD_ASPHALT_Y, 1.0], curb_n, [0.0, 48.0], 0.82);
    for p in [&mut c0, &mut c1, &mut c2, &mut c3] {
        p.uv1_ao[1] = 0.0; // Mode 13.0: alternating Dhaka black-and-white painted curb stones!
    }
    v.extend_from_slice(&[c0, c1, c2, c3]);
    idx.extend_from_slice(&[0, 3, 1, 1, 3, 2]);

    // 2. Flat raised concrete footpath walkway deck
    let mut d0 = PbrVertex::new([bevel_x, FOOTPATH_TOP_Y, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0], 1.0);
    let mut d1 = PbrVertex::new([1.0, FOOTPATH_TOP_Y, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0], 1.0);
    let mut d2 = PbrVertex::new([1.0, FOOTPATH_TOP_Y, 1.0], [0.0, 1.0, 0.0], [1.0, 16.0], 1.0);
    let mut d3 = PbrVertex::new([bevel_x, FOOTPATH_TOP_Y, 1.0], [0.0, 1.0, 0.0], [0.0, 16.0], 1.0);
    for p in [&mut d0, &mut d1, &mut d2, &mut d3] {
        p.uv1_ao[1] = 1.0; // Mode 13.0: Dhaka interlocking sidewalk paving slabs!
    }
    v.extend_from_slice(&[d0, d1, d2, d3]);
    idx.extend_from_slice(&[4, 7, 5, 5, 7, 6]);

    // 3. Outer grounding edge skirt down to y = 0.0
    let mut s0 = PbrVertex::new([1.0, FOOTPATH_TOP_Y, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0], 0.85);
    let mut s1 = PbrVertex::new([1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0], 0.72);
    let mut s2 = PbrVertex::new([1.0, 0.0, 1.0], [1.0, 0.0, 0.0], [1.0, 16.0], 0.72);
    let mut s3 = PbrVertex::new([1.0, FOOTPATH_TOP_Y, 1.0], [1.0, 0.0, 0.0], [0.0, 16.0], 0.85);
    for p in [&mut s0, &mut s1, &mut s2, &mut s3] {
        p.uv1_ao[1] = 1.0;
    }
    v.extend_from_slice(&[s0, s1, s2, s3]);
    idx.extend_from_slice(&[8, 11, 9, 9, 11, 10]);

    let mut m = MeshData {
        vertices: v,
        indices: idx,
    };
    m.compute_tangents();
    m
}

/// Unit flat painted marking quad spanning `[-1, +1] x [-1, +1]` (for zebra crosswalk bars & stop lines).
fn build_unit_marking_quad() -> MeshData {
    let vertices = vec![
        PbrVertex::new([-1.0, 0.0, -1.0], [0.0, 1.0, 0.0], [0.0, 0.0], 1.0),
        PbrVertex::new([1.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0], 1.0),
        PbrVertex::new([1.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 1.0], 1.0),
        PbrVertex::new([-1.0, 0.0, 1.0], [0.0, 1.0, 0.0], [0.0, 1.0], 1.0),
    ];
    let mut m = MeshData {
        vertices,
        indices: vec![0, 3, 1, 1, 3, 2],
    };
    m.compute_tangents();
    m
}

/// Ground-based placeholder box (`y in [0, 2*hy]`) replaced cleanly on stream by `dhaka_buildings.glb`.
fn build_grounded_box(hx: f32, hy: f32, hz: f32) -> MeshData {
    let mut m = MeshData::default();
    m.push_transformed(&build_monolith_box(hx, hy, hz), Mat4::from_translation(Vec3::new(0.0, hy, 0.0)));
    m
}

/// Pivot-centered articulated fallback placeholders replaced seamlessly by `dhaka_protagonist.glb`!
fn build_protagonist_torso_fallback() -> MeshData {
    let mut m = MeshData::default();
    m.push_transformed(&build_monolith_box(0.20, 0.27, 0.12), Mat4::from_translation(Vec3::new(0.0, 0.27, 0.0)));
    m.push_transformed(&build_cylinder(0.105, 0.22, 10, false), Mat4::from_translation(Vec3::new(0.0, 0.72, 0.0)));
    m
}

fn build_protagonist_limb_fallback(radius: f32, length: f32) -> MeshData {
    let mut m = MeshData::default();
    m.push_transformed(
        &build_monolith_box(radius, length * 0.5, radius),
        Mat4::from_translation(Vec3::new(0.0, -length * 0.5, 0.0)),
    );
    m
}

impl DhakaHorizonApp {
    fn build(
        mut renderer: PbrRenderer,
        width: u32,
        height: u32,
        world_seed: u64,
        on_event: Option<js_sys::Function>,
    ) -> Self {
        renderer.set_fog_density(0.0016);
        renderer.set_sky_enabled(true);
        renderer.set_bloom_strength(0.32);

        // 1. Register core Dhaka Horizon PBR Material slots
        let mat_ground = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [2.0, 2.0, 0.0, 0.0],
                factors: [0.85, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 18.0], // Mode 18.0: Natural Multi-Biome Matte Terrain (Fields/Village/Beach/Jungle/Hills)!
            },
            [114, 158, 76, 255],
            [240, 244, 0, 255],
        );
        let mat_urban_ground = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [3.0, 3.0, 0.0, 0.0],
                factors: [0.65, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 18.0], // Mode 18.0: Dry Matte Dhaka Courtyard & Bazaar Paving (ZERO plastic glare!)
            },
            [156, 148, 136, 255],
            [236, 244, 0, 255],
        );
        let mat_ocean_sea = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
                factors: [0.9, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 16.0], // Mode 16.0: Animated Shimmering Bay of Bengal Sea & White Surf Foam!
            },
            [28, 118, 146, 255],
            [248, 22, 6, 255],
        );
        let mat_asphalt = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
                factors: [0.88, 1.0, 1.0, 0.04],
                emissive_flags: [1.0, 1.0, 1.0, 12.0], // Mode 12.0: Gritty Dhaka Urban Avenue markings & yellow dividers!
            },
            [52, 54, 58, 255],
            [225, 206, 6, 255],
        );
        let mat_footpath = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
                factors: [0.85, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 13.0], // Mode 13.0: Dhaka black/white curb + concrete sidewalk slabs!
            },
            [176, 172, 166, 255],
            [225, 198, 6, 255],
        );
        let mat_building = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
                factors: [1.0, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 10.0], // Mode 10.0: Dhaka Glowing Shop Signage & Dusk-Reactive Windows!
            },
            [188, 178, 166, 255],
            [232, 172, 14, 255],
        );
        let mat_world_buildings = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
                factors: [1.0, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 10.0], // Mode 10.0: Skyscraper Offices, Haat Bazaar Lanterns, Mosque & Village Dusk Windows!
            },
            [196, 186, 172, 255],
            [232, 168, 16, 255],
        );
        let mat_street_life = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
                factors: [1.0, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 10.0], // Mode 10.0: Animated LED Billboards, Pan-Stall Bulbs & Signals!
            },
            [184, 152, 118, 255],
            [232, 184, 14, 255],
        );
        let mat_parks = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
                factors: [1.0, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 10.0], // Mode 10.0: Glowing Clock Tower Dials, Bus Lightboxes & Boulevard LEDs!
            },
            [196, 184, 168, 255],
            [232, 182, 16, 255],
        );
        let mat_cockpit = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
                factors: [1.0, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 10.0], // Mode 10.0: Glowing Digital Tachometer, Dhaka GPS Screen & Shift LEDs!
            },
            [42, 44, 50, 255],
            [234, 152, 24, 255],
        );
        let mat_vehicles = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
                factors: [1.0, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 10.0], // Mode 10.0: Glowing Headlights, Bus LED Route Boards & Police Red/Blue Lightbars!
            },
            [188, 192, 198, 255],
            [238, 92, 64, 255],
        );
        let mat_citizens = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
                factors: [0.6, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 17.0], // Mode 17.0: Zero-CPU GPU Citizen Walk/Idle + Selective 16-Color Clothing Tinting!
            },
            [218, 204, 192, 255],
            [232, 218, 0, 255],
        );
        let mat_foliage = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
                factors: [0.8, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 14.0], // Mode 14.0: GPU wind-swaying HD botanical foliage (`dhaka_nature_hd`)!
            },
            [86, 134, 62, 255],
            [224, 240, 0, 255],
        );
        let mat_nature_solid = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
                factors: [0.85, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 0.0], // Solid matte coastal boats, boulders & umbrellas (`dhaka_nature_hd`)!
            },
            [142, 118, 92, 255],
            [228, 224, 0, 255],
        );
        let mat_mountain = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
                factors: [0.95, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 8.0], // Mode 8.0: Scenic Layered Sylhet/Chittagong Mountains (grass foothills -> granite cliff -> misty ridge)!
            },
            [116, 112, 102, 255],
            [220, 236, 0, 255],
        );
        let mat_sky_bird = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
                factors: [0.6, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 15.0], // Mode 15.0: Zero-CPU GPU Wing-Flapping Sky Birds (Black Kites, Crows & Coastal Seagulls)!
            },
            [218, 220, 226, 255],
            [236, 230, 0, 255],
        );
        let mat_banner = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
                factors: [0.8, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 11.0], // Mode 11.0: GPU wind-fluttering Dhaka roadside banners!
            },
            [210, 62, 54, 255],
            [232, 160, 8, 255],
        );
        let mat_car_paint = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [3.0, 4.0, 0.0, 0.0],
                factors: [0.4, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 0.0],
            },
            [216, 220, 226, 255],
            [248, 44, 102, 255],
        );
        let mat_car_carbon = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [6.0, 6.0, 0.0, 0.0],
                factors: [0.6, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 0.0],
            },
            [36, 38, 42, 255],
            [236, 76, 48, 255],
        );

        // 2. Allocate growable GPU-Instanced Batches for the infinite 49-chunk 8-biome Bangladesh open world
        let ground_m = renderer.upload_mesh(&build_unit_chunk_ground_mesh());
        let sea_water_m = renderer.upload_mesh(&build_unit_sea_water_mesh());
        let road_art_m = renderer.upload_mesh(&build_unit_road_arm_mesh(1.0));
        let road_str_m = renderer.upload_mesh(&build_unit_road_arm_mesh(0.0));
        let road_hub_m = renderer.upload_mesh(&build_unit_road_hub_mesh());
        let footpath_m = renderer.upload_mesh(&build_unit_footpath_mesh());
        let marking_m = renderer.upload_mesh(&build_unit_marking_quad());
        let mesh_apartment = renderer.upload_mesh(&build_grounded_box(8.8, 10.5, 8.8));
        let mesh_mall = renderer.upload_mesh(&build_grounded_box(10.7, 11.75, 10.4));
        let mesh_mall_glass = renderer.upload_mesh(&build_grounded_box(5.8, 10.4, 10.45));
        let mesh_shop_large = renderer.upload_mesh(&build_grounded_box(8.0, 4.9, 7.4));
        let mesh_shop_small = renderer.upload_mesh(&build_grounded_box(4.9, 2.4, 4.4));
        let mesh_police_station = renderer.upload_mesh(&build_grounded_box(9.8, 7.25, 8.4));
        let mesh_clock_tower = renderer.upload_mesh(&build_grounded_box(2.8, 9.5, 2.8));
        let mesh_town_skyscraper = renderer.upload_mesh(&build_grounded_box(8.1, 16.0, 7.2));
        let mesh_town_midrise = renderer.upload_mesh(&build_grounded_box(7.4, 9.0, 6.6));
        let mesh_market_arcade = renderer.upload_mesh(&build_grounded_box(8.2, 3.8, 5.2));
        let mesh_heritage_mosque = renderer.upload_mesh(&build_grounded_box(8.8, 7.0, 7.8));
        let mesh_village_tin_bari = renderer.upload_mesh(&build_grounded_box(5.6, 2.6, 4.4));
        let mesh_village_cottage = renderer.upload_mesh(&build_grounded_box(5.8, 2.4, 3.6));
        let mesh_field_farmhouse = renderer.upload_mesh(&build_grounded_box(7.8, 3.4, 4.4));
        let mesh_beach_cabana = renderer.upload_mesh(&build_grounded_box(5.4, 3.6, 4.0));
        let mut tree_mesh_data = MeshData::default();
        tree_mesh_data.push_transformed(&build_cylinder(0.32, 3.8, 6, false), Mat4::from_translation(Vec3::new(0.0, 1.9, 0.0)));
        tree_mesh_data.push_transformed(&build_cylinder(2.2, 5.2, 7, false), Mat4::from_translation(Vec3::new(0.0, 6.2, 0.0)));
        let mesh_tree_krishnachura = renderer.upload_mesh(&tree_mesh_data);
        let mesh_tree_banyan = renderer.upload_mesh(&tree_mesh_data);
        let mesh_tree_palm = renderer.upload_mesh(&tree_mesh_data);
        let mesh_tree_jungle_canopy = renderer.upload_mesh(&tree_mesh_data);
        let mesh_bamboo_grove = renderer.upload_mesh(&tree_mesh_data);
        let mesh_banana_shrub = renderer.upload_mesh(&build_grounded_box(1.4, 1.2, 1.4));
        let mesh_mountain_peak = renderer.upload_mesh(&build_grounded_box(24.0, 16.0, 20.0));
        let mesh_beach_boat = renderer.upload_mesh(&build_grounded_box(2.6, 0.7, 1.1));
        let mesh_sky_bird = renderer.upload_mesh(&build_monolith_box(0.75, 0.06, 0.24));
        let mesh_pan_stall = renderer.upload_mesh(&build_grounded_box(1.3, 1.25, 1.0));
        let mesh_food_cart = renderer.upload_mesh(&build_grounded_box(1.0, 1.2, 0.65));
        let mesh_billboard = renderer.upload_mesh(&build_grounded_box(4.2, 4.8, 0.35));
        let mesh_banner = renderer.upload_mesh(&build_grounded_box(0.6, 2.6, 0.15));
        let mesh_bench = renderer.upload_mesh(&build_grounded_box(1.0, 0.44, 0.35));
        let mesh_signal_pole = renderer.upload_mesh(&build_grounded_box(0.35, 3.2, 0.35));
        let mesh_goalpost = renderer.upload_mesh(&build_grounded_box(3.6, 1.2, 0.8));
        let mesh_cricket_pitch = renderer.upload_mesh(&build_grounded_box(1.4, 0.04, 9.0));
        let mesh_park_wall = renderer.upload_mesh(&build_grounded_box(7.0, 1.0, 0.25));
        let mesh_park_gazebo = renderer.upload_mesh(&build_grounded_box(3.0, 2.5, 3.0));
        let mesh_boulevard_median = renderer.upload_mesh(&build_grounded_box(0.75, 0.4, 8.0));
        let mesh_utility_pole = renderer.upload_mesh(&build_grounded_box(0.25, 4.5, 0.25));
        let mesh_bus_shelter = renderer.upload_mesh(&build_grounded_box(2.7, 1.35, 1.0));
        let mesh_veh_cng = renderer.upload_mesh(&build_grounded_box(0.69, 0.91, 1.38));
        let mesh_veh_rickshaw = renderer.upload_mesh(&build_grounded_box(0.56, 0.94, 1.24));
        let mesh_veh_bus = renderer.upload_mesh(&build_grounded_box(1.26, 1.65, 4.80));
        let mesh_veh_police_suv = renderer.upload_mesh(&build_grounded_box(0.98, 0.99, 2.43));
        let mesh_veh_sedan = renderer.upload_mesh(&build_grounded_box(0.90, 0.73, 2.28));
        let mesh_veh_hatchback = renderer.upload_mesh(&build_grounded_box(0.86, 0.76, 1.97));
        let mesh_veh_bicycle = renderer.upload_mesh(&build_grounded_box(0.34, 0.86, 0.93));
        let mesh_veh_motorbike = renderer.upload_mesh(&build_grounded_box(0.42, 0.78, 1.06));
        let mesh_veh_microbus = renderer.upload_mesh(&build_grounded_box(0.95, 1.05, 2.41));
        let mesh_citizen_urban = renderer.upload_mesh(&build_grounded_box(0.24, 0.87, 0.16));
        let mesh_citizen_traditional = renderer.upload_mesh(&build_grounded_box(0.24, 0.83, 0.18));
        let mesh_citizen_vendor = renderer.upload_mesh(&build_grounded_box(0.25, 0.86, 0.17));
        let mesh_citizen_youth = renderer.upload_mesh(&build_grounded_box(0.23, 0.84, 0.16));

        let park_ground_batch = renderer.add_instanced_batch(ground_m, mat_ground, 0.0, 0.96, 0.0, false, &[]);
        let urban_ground_batch = renderer.add_instanced_batch(ground_m, mat_urban_ground, 0.0, 0.96, 0.0, false, &[]);
        let sea_water_batch = renderer.add_instanced_batch(sea_water_m, mat_ocean_sea, 0.02, 0.09, 0.92, false, &[]);
        let road_arterial_batch = renderer.add_instanced_batch(road_art_m, mat_asphalt, 0.04, 0.80, 0.04, false, &[]);
        let road_street_batch = renderer.add_instanced_batch(road_str_m, mat_asphalt, 0.04, 0.82, 0.04, false, &[]);
        let road_hub_batch = renderer.add_instanced_batch(road_hub_m, mat_asphalt, 0.04, 0.80, 0.04, false, &[]);
        let footpath_batch = renderer.add_instanced_batch(footpath_m, mat_footpath, 0.03, 0.84, 0.02, false, &[]);
        let marking_batch = renderer.add_instanced_batch(marking_m, 0, 0.04, 0.72, 0.02, false, &[]);
        let apartment_batch = renderer.add_instanced_batch(mesh_apartment, mat_building, 1.0, 1.0, 0.06, true, &[]);
        let mall_batch = renderer.add_instanced_batch(mesh_mall, mat_building, 1.0, 1.0, 0.20, true, &[]);
        let mall_glass_batch = renderer.add_instanced_glass_batch(mesh_mall_glass, 0, 0.06, &[]);
        let shop_large_batch = renderer.add_instanced_batch(mesh_shop_large, mat_building, 1.0, 1.0, 0.05, true, &[]);
        let shop_small_batch = renderer.add_instanced_batch(mesh_shop_small, mat_building, 1.0, 1.0, 0.04, true, &[]);
        let police_station_batch = renderer.add_instanced_batch(mesh_police_station, mat_building, 1.0, 1.0, 0.10, true, &[]);
        let clock_tower_batch = renderer.add_instanced_batch(mesh_clock_tower, mat_parks, 1.0, 1.0, 0.06, true, &[]);
        let town_skyscraper_batch = renderer.add_instanced_batch(mesh_town_skyscraper, mat_world_buildings, 1.0, 1.0, 0.25, true, &[]);
        let town_midrise_batch = renderer.add_instanced_batch(mesh_town_midrise, mat_world_buildings, 1.0, 1.0, 0.06, true, &[]);
        let market_arcade_batch = renderer.add_instanced_batch(mesh_market_arcade, mat_world_buildings, 1.0, 1.0, 0.04, true, &[]);
        let heritage_mosque_batch = renderer.add_instanced_batch(mesh_heritage_mosque, mat_world_buildings, 1.0, 1.0, 0.14, true, &[]);
        let village_tin_bari_batch = renderer.add_instanced_batch(mesh_village_tin_bari, mat_world_buildings, 1.0, 1.0, 0.05, true, &[]);
        let village_cottage_batch = renderer.add_instanced_batch(mesh_village_cottage, mat_world_buildings, 1.0, 1.0, 0.0, true, &[]);
        let field_farmhouse_batch = renderer.add_instanced_batch(mesh_field_farmhouse, mat_world_buildings, 1.0, 1.0, 0.04, true, &[]);
        let beach_cabana_batch = renderer.add_instanced_batch(mesh_beach_cabana, mat_world_buildings, 1.0, 1.0, 0.04, true, &[]);
        let tree_krishnachura_batch = renderer.add_instanced_batch(mesh_tree_krishnachura, mat_foliage, 1.0, 1.0, 0.0, true, &[]);
        let tree_banyan_batch = renderer.add_instanced_batch(mesh_tree_banyan, mat_foliage, 1.0, 1.0, 0.0, true, &[]);
        let tree_palm_batch = renderer.add_instanced_batch(mesh_tree_palm, mat_foliage, 1.0, 1.0, 0.0, false, &[]);
        let tree_jungle_batch = renderer.add_instanced_batch(mesh_tree_jungle_canopy, mat_foliage, 1.0, 1.0, 0.0, true, &[]);
        let bamboo_grove_batch = renderer.add_instanced_batch(mesh_bamboo_grove, mat_foliage, 1.0, 1.0, 0.0, false, &[]);
        let banana_shrub_batch = renderer.add_instanced_batch(mesh_banana_shrub, mat_foliage, 1.0, 1.0, 0.0, false, &[]);
        let mountain_peak_batch = renderer.add_instanced_batch(mesh_mountain_peak, mat_mountain, 0.0, 0.94, 0.0, true, &[]);
        let beach_boat_batch = renderer.add_instanced_batch(mesh_beach_boat, mat_nature_solid, 1.0, 1.0, 0.0, true, &[]);
        let stall_batch = renderer.add_instanced_batch(mesh_pan_stall, mat_street_life, 1.0, 1.0, 0.0, true, &[]);
        let food_cart_batch = renderer.add_instanced_batch(mesh_food_cart, mat_street_life, 1.0, 1.0, 0.0, false, &[]);
        let billboard_batch = renderer.add_instanced_batch(mesh_billboard, mat_street_life, 1.0, 1.0, 0.0, true, &[]);
        let banner_batch = renderer.add_instanced_batch(mesh_banner, mat_banner, 1.0, 1.0, 0.0, false, &[]);
        let bench_batch = renderer.add_instanced_batch(mesh_bench, mat_street_life, 1.0, 1.0, 0.0, false, &[]);
        let signal_pole_batch = renderer.add_instanced_batch(mesh_signal_pole, mat_street_life, 1.0, 1.0, 0.0, true, &[]);
        let goalpost_batch = renderer.add_instanced_batch(mesh_goalpost, mat_parks, 1.0, 1.0, 0.0, true, &[]);
        let cricket_pitch_batch = renderer.add_instanced_batch(mesh_cricket_pitch, mat_parks, 1.0, 1.0, 0.0, false, &[]);
        let park_wall_batch = renderer.add_instanced_batch(mesh_park_wall, mat_parks, 1.0, 1.0, 0.0, false, &[]);
        let park_gazebo_batch = renderer.add_instanced_batch(mesh_park_gazebo, mat_parks, 1.0, 1.0, 0.0, true, &[]);
        let boulevard_median_batch = renderer.add_instanced_batch(mesh_boulevard_median, mat_parks, 1.0, 1.0, 0.0, true, &[]);
        let utility_pole_batch = renderer.add_instanced_batch(mesh_utility_pole, mat_parks, 1.0, 1.0, 0.0, false, &[]);
        let bus_shelter_batch = renderer.add_instanced_batch(mesh_bus_shelter, mat_parks, 1.0, 1.0, 0.0, true, &[]);
        let veh_cng_batch = renderer.add_instanced_batch(mesh_veh_cng, mat_vehicles, 1.0, 1.0, 0.18, true, &[]);
        let veh_rickshaw_batch = renderer.add_instanced_batch(mesh_veh_rickshaw, mat_vehicles, 1.0, 1.0, 0.05, false, &[]);
        let veh_bus_batch = renderer.add_instanced_batch(mesh_veh_bus, mat_vehicles, 1.0, 1.0, 0.22, true, &[]);
        let veh_police_suv_batch = renderer.add_instanced_batch(mesh_veh_police_suv, mat_vehicles, 1.0, 1.0, 0.35, true, &[]);
        let veh_sedan_batch = renderer.add_instanced_batch(mesh_veh_sedan, mat_vehicles, 1.0, 1.0, 0.45, true, &[]);
        let veh_hatchback_batch = renderer.add_instanced_batch(mesh_veh_hatchback, mat_vehicles, 1.0, 1.0, 0.40, false, &[]);
        let veh_bicycle_batch = renderer.add_instanced_batch(mesh_veh_bicycle, mat_vehicles, 1.0, 1.0, 0.08, false, &[]);
        let veh_motorbike_batch = renderer.add_instanced_batch(mesh_veh_motorbike, mat_vehicles, 1.0, 1.0, 0.25, false, &[]);
        let veh_microbus_batch = renderer.add_instanced_batch(mesh_veh_microbus, mat_vehicles, 1.0, 1.0, 0.32, true, &[]);
        let citizen_urban_batch = renderer.add_instanced_batch(mesh_citizen_urban, mat_citizens, 0.0, 0.88, 0.0, true, &[]);
        let citizen_traditional_batch = renderer.add_instanced_batch(mesh_citizen_traditional, mat_citizens, 0.0, 0.86, 0.0, true, &[]);
        let citizen_vendor_batch = renderer.add_instanced_batch(mesh_citizen_vendor, mat_citizens, 0.0, 0.90, 0.0, true, &[]);
        let citizen_youth_batch = renderer.add_instanced_batch(mesh_citizen_youth, mat_citizens, 0.0, 0.88, 0.0, false, &[]);
        let bird_batch = renderer.add_instanced_batch(mesh_sky_bird, mat_sky_bird, 0.0, 0.88, 0.0, false, &[]);

        // 3. Boot `OpenWorldEcs` + `ChunkStreamer` around Chunk (0, 0) facing East (+X) straight toward
        //    the Dhaka Clock Tower, Median-Divided Boulevard & Lush Green Roadside Park Field at (1, 0)!
        let spawn_pos = ChunkCoord::new(0, 0).world_center() + Vec3::new(-4.0, 0.30, -3.2);
        let spawn_rot = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let mut world = OpenWorldEcs::new(world_seed);
        let mut chunk_streamer = ChunkStreamer::new(world_seed);
        let mut road_graph = RoadGraph::new(world_seed);
        let mut traffic = TrafficManager::new(world_seed, TARGET_TRAFFIC_COUNT);
        let mut crowd = CrowdManager::new(world_seed, TARGET_CROWD_COUNT);
        let mut physics = PhysicsWorld::new();

        let init_delta = chunk_streamer.update(spawn_pos, &mut world);
        Self::sync_ring0_physics_colliders(&mut physics, world_seed, &init_delta);
        let spawn_fwd = (spawn_rot * Vec3::Z).normalize_or_zero();
        traffic.ensure_populated_with_heading(spawn_pos, spawn_fwd, &mut road_graph, true);
        crowd.ensure_populated_with_heading(spawn_pos, spawn_fwd, &mut road_graph, true);

        // 4. Spawn Player Supercar on the Chunk (0, 0) Gulshan Boulevard facing the Roadside Park & Clock Tower!
        let mut player_rig = VehicleRig::spawn(
            &mut physics,
            spawn_pos,
            spawn_rot,
            VehicleConfig::default(),
        );
        let idle = InputState::default();
        for _ in 0..30 {
            player_rig.apply_forces(&mut physics, &idle, false, true, PHYSICS_FIXED_DT);
            physics.step_substep();
        }
        let (car_pos, car_rot) = player_rig.current_pose(&physics);
        let player_car_entity = world.ecs.spawn((
            Transform { pos: car_pos, rot: car_rot, scale: Vec3::ONE },
            VehicleComp::parked_player_supercar(),
            InstancedMeshRef::static_prop(MeshClass::VehicleSupercar, [0.86, 0.05, 0.06, 0.0], true),
        ));
        world.player.mode = PlayerMode::Driving {
            vehicle: player_car_entity,
            engine_running: true,
        };

        // Real 3D Player Supercar Scene Slots (hot-swapped seamlessly by `vx09_hypercar.glb`!)
        let car_m = Mat4::from_rotation_translation(car_rot, car_pos);
        let mesh_car_chassis = renderer.upload_mesh(&build_grounded_box(0.95, 0.42, 2.2));
        let mesh_car_carbon = renderer.upload_mesh(&build_monolith_box(0.85, 0.08, 1.9));
        let mesh_car_wing = renderer.upload_mesh(&build_monolith_box(0.92, 0.04, 0.22));
        let mesh_car_headlights = renderer.upload_mesh(&build_monolith_box(0.75, 0.06, 0.08));
        let mesh_car_taillights = renderer.upload_mesh(&build_monolith_box(0.78, 0.06, 0.08));
        let mesh_car_glass = renderer.upload_mesh(&build_monolith_box(0.82, 0.28, 1.08));
        let mesh_car_tire = renderer.upload_mesh(&build_cylinder(0.36, 0.26, 12, false));
        let mesh_car_rim = renderer.upload_mesh(&build_cylinder(0.24, 0.28, 10, false));
        let mesh_cockpit = renderer.upload_mesh(&build_monolith_box(0.62, 0.22, 0.72));
        let mesh_steering_wheel = renderer.upload_mesh(&build_cylinder(0.15, 0.04, 12, false));
        let mesh_driver_body = renderer.upload_mesh(&build_cylinder(0.18, 0.50, 8, false));
        let mesh_driver_hands = renderer.upload_mesh(&build_monolith_box(0.16, 0.04, 0.08));

        let player_car_obj = renderer.add_object_with_material(
            mesh_car_chassis,
            mat_car_paint,
            car_m,
            [0.86, 0.05, 0.06, 0.0],
            0.72,
            0.18,
            1.0,
        );
        let player_car_carbon_obj = renderer.add_object_with_material(
            mesh_car_carbon,
            mat_car_carbon,
            car_m,
            [0.14, 0.15, 0.17, 0.0],
            0.35,
            0.32,
            0.25,
        );
        let player_car_wing_obj = renderer.add_object_with_material(
            mesh_car_wing,
            mat_car_carbon,
            car_m,
            [0.12, 0.13, 0.15, 0.0],
            0.35,
            0.30,
            0.25,
        );
        let player_car_head_obj = renderer.add_object_with_material(
            mesh_car_headlights,
            0,
            car_m,
            [1.0, 0.96, 0.88, 2.8],
            0.05,
            0.12,
            0.0,
        );
        let player_car_tail_obj = renderer.add_object_with_material(
            mesh_car_taillights,
            0,
            car_m,
            [1.0, 0.10, 0.14, 3.2],
            0.05,
            0.14,
            0.0,
        );
        // Real 3D Interior Cockpit, Articulated Steering Wheel & Seated Dhaka Driver (hot-swapped by `dhaka_cockpit.glb`!)
        let steer_hub_m = car_m
            * Mat4::from_rotation_translation(
                Quat::from_rotation_x(18.0_f32.to_radians()),
                Vec3::new(-0.35, 0.685, 0.24),
            );
        let player_cockpit_obj = renderer.add_object_with_material(
            mesh_cockpit,
            mat_cockpit,
            car_m,
            [1.0, 1.0, 1.0, 0.0],
            1.0,
            1.0,
            0.0,
        );
        let player_wheel_obj = renderer.add_object_with_material(
            mesh_steering_wheel,
            mat_cockpit,
            steer_hub_m,
            [1.0, 1.0, 1.0, 0.0],
            1.0,
            1.0,
            0.0,
        );
        let player_driver_obj = renderer.add_object_with_material(
            mesh_driver_body,
            mat_cockpit,
            car_m,
            [1.0, 1.0, 1.0, 0.0],
            1.0,
            1.0,
            0.0,
        );
        let player_hands_obj = renderer.add_object_with_material(
            mesh_driver_hands,
            mat_cockpit,
            steer_hub_m,
            [1.0, 1.0, 1.0, 0.0],
            1.0,
            1.0,
            0.0,
        );
        let character_rig = CharacterControllerRig::new(
            car_pos,
            std::f32::consts::FRAC_PI_2,
            CharacterConfig::default(),
        );
        // Articulated 5-Part Dhaka Protagonist (hot-swapped by Blender 5.3 `dhaka_protagonist.glb`,
        // sharing the 1024px `dhaka_cockpit` PBR atlas for 100% visual continuity & 0 KB extra VRAM!)
        let mesh_player_torso = renderer.upload_mesh(&build_protagonist_torso_fallback());
        let mesh_player_arm_l = renderer.upload_mesh(&build_protagonist_limb_fallback(0.058, 0.60));
        let mesh_player_arm_r = renderer.upload_mesh(&build_protagonist_limb_fallback(0.058, 0.60));
        let mesh_player_leg_l = renderer.upload_mesh(&build_protagonist_limb_fallback(0.082, 0.88));
        let mesh_player_leg_r = renderer.upload_mesh(&build_protagonist_limb_fallback(0.082, 0.88));
        let player_torso_obj = renderer.add_object_with_material(
            mesh_player_torso,
            mat_cockpit,
            Mat4::from_translation(car_pos),
            [1.0, 1.0, 1.0, 0.0],
            1.0,
            1.0,
            0.0,
        );
        let player_arm_l_obj = renderer.add_object_with_material(
            mesh_player_arm_l,
            mat_cockpit,
            Mat4::from_translation(car_pos),
            [1.0, 1.0, 1.0, 0.0],
            1.0,
            1.0,
            0.0,
        );
        let player_arm_r_obj = renderer.add_object_with_material(
            mesh_player_arm_r,
            mat_cockpit,
            Mat4::from_translation(car_pos),
            [1.0, 1.0, 1.0, 0.0],
            1.0,
            1.0,
            0.0,
        );
        let player_leg_l_obj = renderer.add_object_with_material(
            mesh_player_leg_l,
            mat_cockpit,
            Mat4::from_translation(car_pos),
            [1.0, 1.0, 1.0, 0.0],
            1.0,
            1.0,
            0.0,
        );
        let player_leg_r_obj = renderer.add_object_with_material(
            mesh_player_leg_r,
            mat_cockpit,
            Mat4::from_translation(car_pos),
            [1.0, 1.0, 1.0, 0.0],
            1.0,
            1.0,
            0.0,
        );
        for obj in [
            player_torso_obj,
            player_arm_l_obj,
            player_arm_r_obj,
            player_leg_l_obj,
            player_leg_r_obj,
        ] {
            renderer.set_object_visible(obj, false);
        }
        // Crystal-clear Alpha-Blended Fresnel laminated cabin glass canopy revealing cockpit & driver!
        let player_car_glass_obj = renderer.add_glass_object(
            mesh_car_glass,
            0,
            car_m,
            [0.60, 0.80, 0.94, 0.18],
            0.04,
        );
        // GPU-instanced 4-wheel tire & forged alloy rim batches (2 draw calls instead of 8 -> -6 draw calls!)
        let init_tires = [InstanceRaw::from_matrix(car_m, [0.09, 0.095, 0.105, 0.0]); 4];
        let init_rims = [InstanceRaw::from_matrix(car_m, [0.82, 0.84, 0.88, 0.0]); 4];
        let player_tire_batch = renderer.add_instanced_batch(mesh_car_tire, 0, 0.08, 0.82, 0.0, true, &init_tires);
        let player_rim_batch = renderer.add_instanced_batch(mesh_car_rim, 0, 0.92, 0.18, 0.4, false, &init_rims);

        let mut camera = Camera::new(width as f32 / height.max(1) as f32);
        camera.fov_y_rad = 55.0_f32.to_radians();
        camera.far = 960.0;
        let init_fwd = (car_rot * Vec3::Z).normalize_or_zero();
        let init_eye = car_pos - init_fwd * 7.2 + Vec3::Y * 2.45;
        let init_target = car_pos + init_fwd * 7.5 + Vec3::Y * 1.05;
        let camera_rig = CinemaCameraRig::new(init_eye, init_target, std::f32::consts::FRAC_PI_2);
        camera.set_look_at(init_eye, init_target, Vec3::Y);

        let now = now_ms();
        let mut app = Self {
            renderer,
            camera,
            pacer: FramePacer::new(60),
            input: InputState::default(),
            world,
            chunk_streamer,
            road_graph,
            traffic,
            crowd,
            physics,
            player_rig,
            character_rig,
            player_car_entity,
            mat_ground,
            mat_urban_ground,
            _mat_ocean_sea: mat_ocean_sea,
            mat_asphalt,
            mat_footpath,
            mat_building,
            mat_world_buildings,
            mat_street_life,
            mat_parks,
            mat_cockpit,
            mat_vehicles,
            mat_citizens,
            mat_foliage,
            mat_nature_solid,
            mat_mountain,
            mat_sky_bird,
            mat_banner,
            mat_car_paint,
            mat_car_carbon,
            mesh_car_chassis,
            mesh_car_glass,
            mesh_car_carbon,
            mesh_car_wing,
            mesh_car_headlights,
            mesh_car_taillights,
            mesh_car_tire,
            mesh_car_rim,
            mesh_cockpit,
            mesh_steering_wheel,
            mesh_driver_body,
            mesh_driver_hands,
            mesh_player_torso,
            mesh_player_arm_l,
            mesh_player_arm_r,
            mesh_player_leg_l,
            mesh_player_leg_r,
            mesh_apartment,
            mesh_mall,
            mesh_mall_glass,
            mesh_shop_large,
            mesh_shop_small,
            mesh_police_station,
            mesh_clock_tower,
            mesh_town_skyscraper,
            mesh_town_midrise,
            mesh_market_arcade,
            mesh_heritage_mosque,
            mesh_village_tin_bari,
            mesh_village_cottage,
            mesh_field_farmhouse,
            mesh_beach_cabana,
            mesh_pan_stall,
            mesh_food_cart,
            mesh_billboard,
            mesh_banner,
            mesh_bench,
            mesh_signal_pole,
            mesh_tree_krishnachura,
            mesh_tree_banyan,
            mesh_tree_palm,
            mesh_tree_jungle_canopy,
            mesh_bamboo_grove,
            mesh_banana_shrub,
            mesh_mountain_peak,
            mesh_beach_boat,
            mesh_sky_bird,
            mesh_goalpost,
            mesh_cricket_pitch,
            mesh_park_wall,
            mesh_park_gazebo,
            mesh_boulevard_median,
            mesh_utility_pole,
            mesh_bus_shelter,
            mesh_veh_cng,
            mesh_veh_rickshaw,
            mesh_veh_bus,
            mesh_veh_police_suv,
            mesh_veh_sedan,
            mesh_veh_hatchback,
            mesh_veh_bicycle,
            mesh_veh_motorbike,
            mesh_veh_microbus,
            mesh_citizen_urban,
            mesh_citizen_traditional,
            mesh_citizen_vendor,
            mesh_citizen_youth,
            player_car_obj,
            player_car_carbon_obj,
            player_car_wing_obj,
            player_car_head_obj,
            player_car_tail_obj,
            player_cockpit_obj,
            player_wheel_obj,
            player_driver_obj,
            player_hands_obj,
            player_torso_obj,
            player_arm_l_obj,
            player_arm_r_obj,
            player_leg_l_obj,
            player_leg_r_obj,
            player_car_glass_obj,
            player_tire_batch,
            player_rim_batch,
            camera_rig,
            cam_mode_label: "CHASE",
            wheel_visual_steer_rad: 0.0,
            car_engine_running: true,
            on_foot_pos: car_pos,
            on_foot_visual_y: car_pos.y,
            on_foot_yaw: std::f32::consts::FRAC_PI_2,
            on_foot_walk_phase: 0.0,
            on_foot_speed_ms: 0.0,
            on_foot_air_blend: 0.0,
            trans_start_pos: car_pos,
            trans_target_pos: car_pos,
            trans_target_yaw: std::f32::consts::FRAC_PI_2,
            hint_msg: "",
            hint_timer: 0.0,
            nearby_prompt: "",
            interact_cooldown_sec: 0.0,
            interactions_done: 0,
            nitro_pct: 100.0,
            exploration_score: 0.0,
            wing_pitch_rad: 0.0,
            last_car_pos: car_pos,
            park_ground_batch,
            urban_ground_batch,
            sea_water_batch,
            road_arterial_batch,
            road_street_batch,
            road_hub_batch,
            footpath_batch,
            marking_batch,
            apartment_batch,
            mall_batch,
            mall_glass_batch,
            shop_large_batch,
            shop_small_batch,
            police_station_batch,
            clock_tower_batch,
            town_skyscraper_batch,
            town_midrise_batch,
            market_arcade_batch,
            heritage_mosque_batch,
            village_tin_bari_batch,
            village_cottage_batch,
            field_farmhouse_batch,
            beach_cabana_batch,
            tree_krishnachura_batch,
            tree_banyan_batch,
            tree_palm_batch,
            tree_jungle_batch,
            bamboo_grove_batch,
            banana_shrub_batch,
            mountain_peak_batch,
            beach_boat_batch,
            stall_batch,
            food_cart_batch,
            billboard_batch,
            banner_batch,
            bench_batch,
            signal_pole_batch,
            goalpost_batch,
            cricket_pitch_batch,
            park_wall_batch,
            park_gazebo_batch,
            boulevard_median_batch,
            utility_pole_batch,
            bus_shelter_batch,
            veh_cng_batch,
            veh_rickshaw_batch,
            veh_bus_batch,
            veh_police_suv_batch,
            veh_sedan_batch,
            veh_hatchback_batch,
            veh_bicycle_batch,
            veh_motorbike_batch,
            veh_microbus_batch,
            citizen_urban_batch,
            citizen_traditional_batch,
            citizen_vendor_batch,
            citizen_youth_batch,
            bird_batch,
            bird_instances: Vec::with_capacity(180),
            signal_instances: Vec::with_capacity(16),
            parked_cng: (Vec::new(), 0),
            parked_rickshaw: (Vec::new(), 0),
            parked_bus: (Vec::new(), 0),
            parked_police: (Vec::new(), 0),
            parked_sedan: (Vec::new(), 0),
            parked_hatch: (Vec::new(), 0),
            traffic_upload_buf: Vec::with_capacity(96),
            ring0_street_lights: Vec::with_capacity(64),
            paused: false,
            destroyed: false,
            last_ts_ms: now,
            last_telemetry_ms: now,
            on_event,
        };
        app.rebuild_static_city_batches();
        app.sync_visuals();
        app
    }

    /// Attaches multi-material Ring-0 Rapier3D road, beveled `+0.16m` footpath curb, park grass,
    /// and building colliders when entering Ring 0, detaching cleanly on exit (strictly 9 chunks active!).
    fn sync_ring0_physics_colliders(
        physics: &mut PhysicsWorld,
        world_seed: u64,
        delta: &ChunkStreamingDelta,
    ) {
        for &coord in &delta.left_ring0 {
            physics.remove_chunk_colliders((coord.cx, coord.cz));
        }
        for &(coord, district) in &delta.entered_ring0 {
            let key = (coord.cx, coord.cz);
            let road_phys = build_chunk_road_physics(coord, world_seed, district);
            let surfaces: Vec<SurfaceMaterial> = road_phys
                .surfaces
                .iter()
                .map(|s| match s {
                    RoadSurfaceKind::Asphalt => SurfaceMaterial::WetAsphalt,
                    RoadSurfaceKind::FootpathCurb => SurfaceMaterial::ApexCurb,
                    RoadSurfaceKind::ParkGrass => SurfaceMaterial::GravelShoulder,
                })
                .collect();
            physics.add_chunk_static_trimesh(
                key,
                &road_phys.vertices,
                &road_phys.indices,
                surfaces,
                0.78,
                0.05,
            );
            for b in chunk_building_colliders(coord, world_seed, district) {
                physics.add_chunk_static_box(key, b.center, Quat::IDENTITY, b.half_extents, 0.35, 0.12);
            }
        }
    }

    /// Rebuilds static GPU-instanced city, roadside park & procedural 2/3/4-way road batches,
    /// partitioning Ring-0 shadow casters first so CSM shadows only rasterize nearby structures!
    fn rebuild_static_city_batches(&mut self) {
        let n_chunks = self.chunk_streamer.loaded_chunks.len();
        let mut park_ground_insts = Vec::with_capacity(n_chunks);
        let mut urban_ground_insts = Vec::with_capacity(n_chunks / 2 + 4);
        let mut sea_water_insts = Vec::with_capacity(24);
        let mut arterial_insts = Vec::with_capacity(n_chunks * 2);
        let mut street_insts = Vec::with_capacity(n_chunks * 2);
        let mut hub_insts = Vec::with_capacity(n_chunks);
        let mut footpath_insts = Vec::with_capacity(n_chunks * 8);
        let mut marking_insts = Vec::with_capacity(n_chunks * 24);
        let loaded: Vec<(ChunkCoord, DhakaDistrict)> = self
            .chunk_streamer
            .loaded_chunks
            .iter()
            .map(|(&c, &(_r, d))| (c, d))
            .collect();

        for (coord, district) in loaded {
            let c = coord.world_center();
            match district {
                DhakaDistrict::RoadsideParkField => {
                    park_ground_insts.push(InstanceRaw::from_matrix(
                        Mat4::from_translation(c),
                        [0.84, 1.04, 0.68, 0.0], // Sunlit green agricultural & sports meadow!
                    ));
                }
                DhakaDistrict::ResidentialLane => {
                    park_ground_insts.push(InstanceRaw::from_matrix(
                        Mat4::from_translation(c),
                        [0.72, 0.88, 0.62, 0.0], // Leafy Garden Suburb lawn
                    ));
                }
                DhakaDistrict::RuralVillage => {
                    park_ground_insts.push(InstanceRaw::from_matrix(
                        Mat4::from_translation(c),
                        [0.88, 0.92, 0.66, 0.0], // Sunlit Bangladesh village turf & warm courtyard earth!
                    ));
                }
                DhakaDistrict::CoastalSea => {
                    park_ground_insts.push(InstanceRaw::from_matrix(
                        Mat4::from_translation(c),
                        [1.12, 0.98, 0.74, 0.0], // Warm golden Cox's Bazar coastal beach sand!
                    ));
                }
                DhakaDistrict::MountainHills => {
                    park_ground_insts.push(InstanceRaw::from_matrix(
                        Mat4::from_translation(c),
                        [0.68, 0.86, 0.58, 0.0], // Lush Sylhet highland hillside emerald grass!
                    ));
                }
                DhakaDistrict::TropicalJungle => {
                    park_ground_insts.push(InstanceRaw::from_matrix(
                        Mat4::from_translation(c),
                        [0.52, 0.74, 0.44, 0.0], // Deep shaded tropical rainforest floor!
                    ));
                }
                DhakaDistrict::OldTownBazaar => {
                    urban_ground_insts.push(InstanceRaw::from_matrix(
                        Mat4::from_translation(c),
                        [0.86, 0.78, 0.70, 0.0], // Matte dry brick-dust Old Dhaka bazaar courtyard!
                    ));
                }
                DhakaDistrict::CommercialHub => {
                    urban_ground_insts.push(InstanceRaw::from_matrix(
                        Mat4::from_translation(c),
                        [0.80, 0.79, 0.76, 0.0], // Clean matte dry Gulshan paved urban plaza!
                    ));
                }
            }

            let road = self.road_graph.get_or_generate(coord);

            // Place Animated Shimmering Bay of Bengal Sea Water & White Surf Foam on CoastalSea beaches!
            if district == DhakaDistrict::CoastalSea {
                let shore_z = c.z - (road.hub_half_extent + 6.5);
                let sea_depth = (CHUNK_SIZE_M * 0.5 - (road.hub_half_extent + 6.5)).max(12.0);
                if let Some(south_arm) = road.arm(spielcade_world::CardinalDir::South) {
                    // Flank any coastal South connector road cleanly with dry golden beach verges & turquoise surf!
                    let cw = south_arm.asphalt_half_width + south_arm.sidewalk_width + 4.0;
                    let side_w = ((CHUNK_SIZE_M * 0.5) - cw).max(4.0);
                    let half_w = side_w * 0.5;
                    for sign in [-1.0_f32, 1.0_f32] {
                        let wx = c.x + sign * (cw + half_w);
                        sea_water_insts.push(InstanceRaw::from_matrix(
                            Mat4::from_scale_rotation_translation(
                                Vec3::new(half_w, 1.0, sea_depth),
                                Quat::IDENTITY,
                                Vec3::new(wx, 0.0, shore_z),
                            ),
                            [1.0, 1.0, 1.0, 0.0],
                        ));
                    }
                } else {
                    // Uninterrupted 128m-wide golden shoreline with shimmering turquoise Bay Sea waves!
                    sea_water_insts.push(InstanceRaw::from_matrix(
                        Mat4::from_scale_rotation_translation(
                            Vec3::new(CHUNK_SIZE_M * 0.5, 1.0, sea_depth),
                            Quat::IDENTITY,
                            Vec3::new(c.x, 0.0, shore_z),
                        ),
                        [1.0, 1.0, 1.0, 0.0],
                    ));
                }
            }

            let vis = build_chunk_road_visuals_for_biome(road, district);
            for d in vis.arterial_arms {
                arterial_insts.push(InstanceRaw::from_matrix(d.model, d.tint_emissive));
            }
            for d in vis.street_arms {
                street_insts.push(InstanceRaw::from_matrix(d.model, d.tint_emissive));
            }
            for d in vis.hubs {
                hub_insts.push(InstanceRaw::from_matrix(d.model, d.tint_emissive));
            }
            for d in vis.footpaths {
                footpath_insts.push(InstanceRaw::from_matrix(d.model, d.tint_emissive));
            }
            for d in vis.markings {
                marking_insts.push(InstanceRaw::from_matrix(d.model, d.tint_emissive));
            }
        }
        self.renderer.update_instanced_batch(self.park_ground_batch, &park_ground_insts);
        self.renderer.update_instanced_batch(self.urban_ground_batch, &urban_ground_insts);
        self.renderer.update_instanced_batch(self.sea_water_batch, &sea_water_insts);
        self.renderer.update_instanced_batch(self.road_arterial_batch, &arterial_insts);
        self.renderer.update_instanced_batch(self.road_street_batch, &street_insts);
        self.renderer.update_instanced_batch(self.road_hub_batch, &hub_insts);
        self.renderer.update_instanced_batch(self.footpath_batch, &footpath_insts);
        self.renderer.update_instanced_batch(self.marking_batch, &marking_insts);

        let buckets = self.world.collect_instanced_draws();
        // Partition Ring-0 shadow casters first (`casts_shadow == true`) -> cuts shadow GPU cost by ~78%!
        let collect_shadow_partitioned = |class: MeshClass| -> (Vec<InstanceRaw>, u32) {
            let Some(list) = buckets.get(&class) else {
                return (Vec::new(), 0);
            };
            let mut out = Vec::with_capacity(list.len());
            for d in list.iter().filter(|d| d.casts_shadow) {
                out.push(InstanceRaw::from_matrix(d.model, d.tint_emissive));
            }
            let shadow_cnt = out.len() as u32;
            for d in list.iter().filter(|d| !d.casts_shadow) {
                out.push(InstanceRaw::from_matrix(d.model, d.tint_emissive));
            }
            (out, shadow_cnt)
        };

        let mut upload_class = |batch: usize, class: MeshClass| {
            let (insts, shadow_cnt) = collect_shadow_partitioned(class);
            self.renderer
                .update_instanced_batch_with_shadow_count(batch, &insts, shadow_cnt);
        };

        upload_class(self.apartment_batch, MeshClass::DhakaApartment);
        upload_class(self.mall_batch, MeshClass::ShoppingMall);
        upload_class(self.shop_large_batch, MeshClass::CornerShopLarge);
        upload_class(self.shop_small_batch, MeshClass::CornerShopSmall);
        upload_class(self.police_station_batch, MeshClass::PoliceStation);
        upload_class(self.clock_tower_batch, MeshClass::DhakaClockTower);
        upload_class(self.town_skyscraper_batch, MeshClass::TownGlassSkyscraper);
        upload_class(self.town_midrise_batch, MeshClass::TownTerraceMidrise);
        upload_class(self.market_arcade_batch, MeshClass::MarketHaatArcade);
        upload_class(self.heritage_mosque_batch, MeshClass::HeritageMosque);
        upload_class(self.village_tin_bari_batch, MeshClass::VillageTinBari);
        upload_class(self.village_cottage_batch, MeshClass::VillageCottage);
        upload_class(self.field_farmhouse_batch, MeshClass::FieldFarmhouse);
        upload_class(self.beach_cabana_batch, MeshClass::BeachResortCabana);
        upload_class(self.tree_krishnachura_batch, MeshClass::TreeKrishnachura);
        upload_class(self.tree_banyan_batch, MeshClass::TreeBanyan);
        upload_class(self.tree_palm_batch, MeshClass::TreePalm);
        upload_class(self.tree_jungle_batch, MeshClass::TreeJungleCanopy);
        upload_class(self.bamboo_grove_batch, MeshClass::JungleBambooGrove);
        upload_class(self.banana_shrub_batch, MeshClass::FieldBananaShrub);
        upload_class(self.mountain_peak_batch, MeshClass::MountainPeakRidge);
        upload_class(self.beach_boat_batch, MeshClass::CoastalBeachBoat);
        upload_class(self.stall_batch, MeshClass::PanTeaStall);
        upload_class(self.food_cart_batch, MeshClass::StreetFoodCart);
        upload_class(self.billboard_batch, MeshClass::OverheadBillboard);
        upload_class(self.banner_batch, MeshClass::RoadsideBanner);
        upload_class(self.bench_batch, MeshClass::RoadsideBench);
        upload_class(self.signal_pole_batch, MeshClass::TrafficSignal);
        upload_class(self.goalpost_batch, MeshClass::FootballGoalpost);
        upload_class(self.cricket_pitch_batch, MeshClass::CricketPitch);
        upload_class(self.park_wall_batch, MeshClass::ParkBoundaryWall);
        upload_class(self.park_gazebo_batch, MeshClass::ParkGazebo);
        upload_class(self.boulevard_median_batch, MeshClass::BoulevardMedian);
        upload_class(self.utility_pole_batch, MeshClass::DhakaUtilityPole);
        upload_class(self.bus_shelter_batch, MeshClass::BusStopShelter);
        // Cache Ring-0 static parked vehicles per class so live 48-vehicle traffic uploads with 0 ECS scan!
        self.parked_cng = collect_shadow_partitioned(MeshClass::VehicleCngAuto);
        self.parked_rickshaw = collect_shadow_partitioned(MeshClass::VehicleRickshaw);
        self.parked_bus = collect_shadow_partitioned(MeshClass::VehicleCityBus);
        self.parked_police = collect_shadow_partitioned(MeshClass::VehiclePoliceSuv);
        self.parked_sedan = collect_shadow_partitioned(MeshClass::VehicleSedan);
        self.parked_hatch = collect_shadow_partitioned(MeshClass::VehicleHatchback);
        self.upload_live_traffic_batches(self.last_car_pos);

        // GPU-instanced translucent Fresnel atrium glass fronts for all Dhaka Shopping Malls
        let mall_glass_insts: Vec<InstanceRaw> = buckets
            .get(&MeshClass::ShoppingMall)
            .map(|l| {
                l.iter()
                    .map(|d| InstanceRaw::from_matrix(d.model, [0.42, 0.72, 0.88, 0.30]))
                    .collect()
            })
            .unwrap_or_default();
        self.renderer
            .update_instanced_batch(self.mall_glass_batch, &mall_glass_insts);

        // Cache Ring-0 dynamic streetlamp, Pan-stall tungsten bulb & Clock Tower light anchors
        // (zero per-frame ECS scan; streamed into the 10-light Forward+ budget nearest the player!)
        self.ring0_street_lights.clear();
        if let Some(medians) = buckets.get(&MeshClass::BoulevardMedian) {
            for d in medians {
                let p = d.model.w_axis.truncate() + Vec3::Y * 7.6;
                self.ring0_street_lights.push((p, [1.0, 0.86, 0.62], 105.0, 34.0));
            }
        }
        if let Some(signals) = buckets.get(&MeshClass::TrafficSignal) {
            for d in signals {
                let p = d.model.w_axis.truncate() + Vec3::Y * 7.0;
                self.ring0_street_lights.push((p, [1.0, 0.88, 0.66], 92.0, 30.0));
            }
        }
        if let Some(towers) = buckets.get(&MeshClass::DhakaClockTower) {
            for d in towers {
                let p = d.model.w_axis.truncate() + Vec3::Y * 14.0;
                self.ring0_street_lights.push((p, [1.0, 0.82, 0.48], 135.0, 42.0));
            }
        }
        if let Some(stalls) = buckets.get(&MeshClass::PanTeaStall) {
            for d in stalls {
                let p = d.model.w_axis.truncate() + Vec3::Y * 2.25;
                self.ring0_street_lights.push((p, [1.0, 0.72, 0.34], 42.0, 18.0));
            }
        }
    }

    /// Merges cached static roadside parked vehicles with all 80 live autonomous `TrafficManager`
    /// vehicles across all 9 Dhaka vehicle archetypes (`55m` CSM shadow culling!).
    fn upload_live_traffic_batches(&mut self, focus_pos: Vec3) {
        let shadow_r2 = 55.0_f32 * 55.0_f32;
        let empty_parked: &[InstanceRaw] = &[];
        let groups: [(usize, MeshClass, usize); 9] = [
            (self.veh_cng_batch, MeshClass::VehicleCngAuto, 0),
            (self.veh_rickshaw_batch, MeshClass::VehicleRickshaw, 1),
            (self.veh_bus_batch, MeshClass::VehicleCityBus, 2),
            (self.veh_police_suv_batch, MeshClass::VehiclePoliceSuv, 3),
            (self.veh_sedan_batch, MeshClass::VehicleSedan, 4),
            (self.veh_hatchback_batch, MeshClass::VehicleHatchback, 5),
            (self.veh_bicycle_batch, MeshClass::VehicleBicycle, 6),
            (self.veh_motorbike_batch, MeshClass::VehicleMotorbike, 7),
            (self.veh_microbus_batch, MeshClass::VehicleMicrobus, 8),
        ];

        for (batch, class, slot_idx) in groups {
            let (parked_vec, parked_shadows): (&[InstanceRaw], usize) = match slot_idx {
                0 => (&self.parked_cng.0, self.parked_cng.1 as usize),
                1 => (&self.parked_rickshaw.0, self.parked_rickshaw.1 as usize),
                2 => (&self.parked_bus.0, self.parked_bus.1 as usize),
                3 => (&self.parked_police.0, self.parked_police.1 as usize),
                4 => (&self.parked_sedan.0, self.parked_sedan.1 as usize),
                5 => (&self.parked_hatch.0, self.parked_hatch.1 as usize),
                _ => (empty_parked, 0),
            };
            self.traffic_upload_buf.clear();
            // 1. Shadow-casting prefix: nearby parked + nearby live moving vehicles (<= 55m from focus)
            let p_shad = parked_shadows.min(parked_vec.len());
            self.traffic_upload_buf.extend_from_slice(&parked_vec[..p_shad]);
            for v in &self.traffic.vehicles {
                if v.mesh_class() == class {
                    let d2 = (v.pos.x - focus_pos.x).powi(2) + (v.pos.z - focus_pos.z).powi(2);
                    if d2 <= shadow_r2 {
                        self.traffic_upload_buf
                            .push(InstanceRaw::from_matrix(v.model_matrix(), v.tint_emissive));
                    }
                }
            }
            let total_shadows = self.traffic_upload_buf.len() as u32;
            // 2. Non-shadow tail: distant parked + distant live vehicles (> 55m)
            self.traffic_upload_buf.extend_from_slice(&parked_vec[p_shad..]);
            for v in &self.traffic.vehicles {
                if v.mesh_class() == class {
                    let d2 = (v.pos.x - focus_pos.x).powi(2) + (v.pos.z - focus_pos.z).powi(2);
                    if d2 > shadow_r2 {
                        self.traffic_upload_buf
                            .push(InstanceRaw::from_matrix(v.model_matrix(), v.tint_emissive));
                    }
                }
            }
            self.renderer
                .update_instanced_batch_with_shadow_count(batch, &self.traffic_upload_buf, total_shadows);
        }
    }

    /// Uploads all 168 living Mode 17.0 Bangladeshi citizens across 4 GPU-instanced batches
    /// (with crisp 40m CSM shadow partitioning -> ~30–40 nearby shadow casters, 4 draw calls total!).
    fn upload_live_crowd_batches(&mut self, focus_pos: Vec3) {
        let shadow_r2 = 40.0_f32 * 40.0_f32;
        let groups: [(usize, MeshClass); 4] = [
            (self.citizen_urban_batch, MeshClass::CitizenUrbanWalker),
            (self.citizen_traditional_batch, MeshClass::CitizenTraditionalLocal),
            (self.citizen_vendor_batch, MeshClass::CitizenMarketVendor),
            (self.citizen_youth_batch, MeshClass::CitizenFieldYouth),
        ];

        for (batch, class) in groups {
            self.traffic_upload_buf.clear();
            for c in &self.crowd.citizens {
                if c.mesh_class() == class {
                    let d2 = (c.pos.x - focus_pos.x).powi(2) + (c.pos.z - focus_pos.z).powi(2);
                    if d2 <= shadow_r2 {
                        self.traffic_upload_buf
                            .push(InstanceRaw::from_matrix(c.model_matrix(), c.tint_emissive()));
                    }
                }
            }
            let total_shadows = self.traffic_upload_buf.len() as u32;
            for c in &self.crowd.citizens {
                if c.mesh_class() == class {
                    let d2 = (c.pos.x - focus_pos.x).powi(2) + (c.pos.z - focus_pos.z).powi(2);
                    if d2 > shadow_r2 {
                        self.traffic_upload_buf
                            .push(InstanceRaw::from_matrix(c.model_matrix(), c.tint_emissive()));
                    }
                }
            }
            self.renderer
                .update_instanced_batch_with_shadow_count(batch, &self.traffic_upload_buf, total_shadows);
        }
    }

    fn tick(&mut self, dt: f32) {
        if self.hint_timer > 0.0 {
            self.hint_timer = (self.hint_timer - dt).max(0.0);
            if self.hint_timer <= 0.0 {
                self.hint_msg = "";
            }
        }
        if self.interact_cooldown_sec > 0.0 {
            self.interact_cooldown_sec = (self.interact_cooldown_sec - dt).max(0.0);
        }

        let (car_pos_pre, car_rot_pre) = self.player_rig.current_pose(&self.physics);

        // 1. Engine Ignition Toggle (`I`) — silences engine, cuts headlights & holds parking brake!
        if self.input.take_just_pressed(InputState::KEY_IGNITION) {
            if let Some(next_on) = self.world.player.toggle_ignition() {
                self.car_engine_running = next_on;
                if let Ok(mut vc) = self.world.ecs.get::<&mut VehicleComp>(self.player_car_entity) {
                    vc.engine_running = next_on;
                }
                self.hint_msg = if next_on { "ENGINE STARTED" } else { "ENGINE SHUT OFF — PRESS I TO START" };
                self.hint_timer = 1.8;
            }
        }

        // 2. Enter / Exit Vehicle (`F`) & Dhaka Street-Life Proximity Interactions (`E`)!
        let pressed_f = self.input.take_just_pressed(InputState::KEY_EXIT_ENTER);
        let pressed_e = self.input.take_just_pressed(InputState::KEY_ACTION);
        let near_street_prop = if self.world.player.mode == PlayerMode::OnFoot {
            find_nearest_interactable(&self.world, self.on_foot_pos)
        } else {
            None
        };
        let dist_to_car_pre = Vec3::new(
            self.on_foot_pos.x - car_pos_pre.x,
            0.0,
            self.on_foot_pos.z - car_pos_pre.z,
        )
        .length();
        self.nearby_prompt = match self.world.player.mode {
            PlayerMode::Sitting { .. } => "RESTING ON BENCH — Press E or Move to Stand Up",
            PlayerMode::OnFoot => {
                if let Some(prop) = near_street_prop {
                    prop.prompt_text()
                } else if dist_to_car_pre <= ENTER_VEHICLE_RADIUS_M {
                    "Press F — Enter VX-09 Supercar"
                } else {
                    ""
                }
            }
            _ => "",
        };

        if pressed_f || pressed_e {
            match self.world.player.mode {
                PlayerMode::Driving { .. } => {
                    let speed_kmh = self.player_rig.telemetry.speed_kmh;
                    match self.world.player.try_begin_exit(speed_kmh) {
                        Ok(_veh) => {
                            let (safe_pos, safe_yaw) = self.physics.find_safe_vehicle_exit(
                                car_pos_pre,
                                car_rot_pre,
                                self.player_rig.body,
                            );
                            self.trans_start_pos = car_pos_pre + car_rot_pre * Vec3::new(-0.55, 0.25, -0.15);
                            self.trans_target_pos = safe_pos;
                            self.trans_target_yaw = safe_yaw;
                            self.on_foot_pos = self.trans_start_pos;
                            self.on_foot_visual_y = self.trans_start_pos.y;
                            self.on_foot_yaw = safe_yaw;
                            self.camera_rig.align_on_foot_yaw(safe_yaw);
                            self.on_foot_speed_ms = 2.6;
                            self.on_foot_air_blend = 0.0;
                            self.character_rig.teleport(safe_pos, safe_yaw);
                            if let Ok(mut vc) = self.world.ecs.get::<&mut VehicleComp>(self.player_car_entity) {
                                vc.occupied_by_player = false;
                            }
                            self.hint_msg = "STEPPING OUT ONTO DHAKA FOOTPATH";
                            self.hint_timer = 1.4;
                        }
                        Err(msg) => {
                            self.hint_msg = msg;
                            self.hint_timer = 2.0;
                        }
                    }
                }
                PlayerMode::Sitting { .. } => {
                    if let Some((seat_pos, seat_yaw)) = self.world.player.stand_up() {
                        let stand_dir = Vec3::new(seat_yaw.sin(), 0.0, seat_yaw.cos());
                        let cand = seat_pos + stand_dir * 0.90;
                        let gy = self.physics.sample_ground_height(cand, Some(self.player_rig.body));
                        let stand_pos = Vec3::new(cand.x, gy, cand.z);
                        self.on_foot_pos = stand_pos;
                        self.on_foot_visual_y = gy;
                        self.on_foot_yaw = seat_yaw;
                        self.character_rig.teleport(stand_pos, seat_yaw);
                        self.hint_msg = "STANDING UP";
                        self.hint_timer = 0.9;
                    }
                }
                PlayerMode::OnFoot => {
                    // `F` always prioritizes re-entering the parked VX-09 supercar;
                    // `E` prioritizes Dhaka street-life stalls/carts/benches/viewpoints, falling back to car entry!
                    let mut handled_street = false;
                    if pressed_e && self.interact_cooldown_sec <= 0.0 {
                        if let Some(target) = near_street_prop {
                            let outcome = execute_interaction(&mut self.world, &target);
                            self.exploration_score += outcome.score_bonus;
                            self.nitro_pct = (self.nitro_pct + outcome.nitro_bonus).min(100.0);
                            self.hint_msg = outcome.message;
                            self.hint_timer = 2.6;
                            self.interact_cooldown_sec = 0.75;
                            if outcome.succeeded {
                                self.interactions_done = self.interactions_done.saturating_add(1);
                            }
                            if let Some((seat_pos, seat_yaw)) = outcome.sat_on_bench {
                                self.on_foot_pos = seat_pos;
                                self.on_foot_visual_y = seat_pos.y;
                                self.on_foot_yaw = seat_yaw;
                                self.on_foot_speed_ms = 0.0;
                                self.on_foot_air_blend = 0.0;
                                self.camera_rig.align_on_foot_yaw(seat_yaw);
                            } else if let Some(look_yaw) = outcome.look_toward_yaw {
                                self.on_foot_yaw = look_yaw;
                                self.camera_rig.align_on_foot_yaw(look_yaw);
                            }
                            handled_street = true;
                        }
                    }
                    if !handled_street && self.world.player.try_begin_enter(self.player_car_entity, dist_to_car_pre) {
                        self.trans_start_pos = self.on_foot_pos;
                        self.trans_target_pos = car_pos_pre + car_rot_pre * Vec3::new(-0.45, 0.25, -0.15);
                        self.hint_msg = "ENTERING VX-09 SUPERCAR";
                        self.hint_timer = 1.2;
                    }
                }
                _ => {}
            }
        }

        // Advance smooth Entering / Exiting animations
        if let Some(reached) = self.world.player.tick_mode_transition(dt) {
            match reached {
                PlayerMode::OnFoot => {
                    self.on_foot_pos = self.trans_target_pos;
                    self.on_foot_visual_y = self.trans_target_pos.y;
                    self.on_foot_yaw = self.trans_target_yaw;
                    self.on_foot_speed_ms = 0.0;
                    self.character_rig.teleport(self.trans_target_pos, self.trans_target_yaw);
                }
                PlayerMode::Driving { engine_running, .. } => {
                    self.car_engine_running = engine_running;
                    if let Ok(mut vc) = self.world.ecs.get::<&mut VehicleComp>(self.player_car_entity) {
                        vc.occupied_by_player = true;
                        vc.engine_running = engine_running;
                    }
                }
                _ => {}
            }
        }

        if self.input.take_just_pressed(InputState::KEY_RADIO_NEXT) {
            self.world.player.radio = self.world.player.radio.next();
        }
        let cycle_cam_pressed = self.input.take_just_pressed(InputState::KEY_CAMERA);
        if self.input.take_just_pressed(InputState::KEY_TIME_SKIP) {
            // Cycle Golden Hour -> Dusk/Neon Night -> Midnight -> Dawn -> Sunlit Noon in +4h steps!
            self.world.clock.time_of_day_hours = (self.world.clock.time_of_day_hours + 4.0) % 24.0;
        }

        self.world.tick_ambient_systems(dt);

        // Stream live 24h Dhaka sun/moon direction, cloud cover, monsoon wetness & wind into Renderer v3.0
        self.renderer.set_environment(EnvironmentState::from_world_cycle(
            self.world.clock.time_of_day_hours,
            self.world.clock.sun_direction(),
            self.world.weather.road_wetness,
            self.world.weather.cloud_cover,
            self.world.weather.wind_xz,
            self.world.clock.night_lights_factor(),
        ));

        let is_driving_input = self.world.player.mode.is_in_vehicle();
        let engine_on = self.world.player.is_engine_running();
        let wants_boost = is_driving_input && engine_on && self.input.is_down(InputState::KEY_BOOST) && self.nitro_pct > 2.0;
        if wants_boost {
            self.nitro_pct = (self.nitro_pct - dt * 24.0).max(0.0);
        } else {
            let drift_bonus = if is_driving_input && self.player_rig.telemetry.is_drifting { 14.0 } else { 5.5 };
            self.nitro_pct = (self.nitro_pct + dt * drift_bonus).min(100.0);
        }

        // Only forward driving inputs to the car when the player is seated inside with engine ON!
        let parked_input = InputState::default();
        let car_input = if is_driving_input && engine_on {
            &self.input
        } else {
            &parked_input
        };
        let hold_park_brake = !is_driving_input || (!engine_on && self.player_rig.telemetry.speed_kmh < 6.0);
        for _ in 0..2 {
            self.player_rig.apply_forces(
                &mut self.physics,
                car_input,
                wants_boost,
                hold_park_brake,
                PHYSICS_FIXED_DT,
            );
            self.physics.step_substep();
        }

        let (car_pos, car_rot) = self.player_rig.current_pose(&self.physics);
        if let Ok(mut xf) = self.world.ecs.get::<&mut Transform>(self.player_car_entity) {
            xf.pos = car_pos;
            xf.rot = car_rot;
        }

        // 3. On-Foot Rapier3D KinematicCharacterController & Smooth Door Transitions
        //    (Automatic +0.16m Dhaka footpath curb step-climbing, diagonal wall sliding & Space jump!)
        match self.world.player.mode {
            PlayerMode::ExitingVehicle { progress, .. } => {
                let s = progress * progress * (3.0 - 2.0 * progress);
                self.on_foot_pos = self.trans_start_pos.lerp(self.trans_target_pos, s);
                self.on_foot_visual_y = self.on_foot_pos.y;
                self.on_foot_yaw = self.trans_target_yaw;
                self.on_foot_speed_ms = 2.6;
                self.on_foot_walk_phase = (self.on_foot_walk_phase + dt * 7.5) % std::f32::consts::TAU;
                self.on_foot_air_blend = 0.0;
            }
            PlayerMode::EnteringVehicle { progress, .. } => {
                let s = progress * progress * (3.0 - 2.0 * progress);
                let target_door = car_pos + car_rot * Vec3::new(-0.45, 0.25, -0.15);
                self.on_foot_pos = self.trans_start_pos.lerp(target_door, s);
                self.on_foot_visual_y = self.on_foot_pos.y;
                let to_door = Vec3::new(target_door.x - self.trans_start_pos.x, 0.0, target_door.z - self.trans_start_pos.z);
                if to_door.length_squared() > 0.01 {
                    self.on_foot_yaw = to_door.x.atan2(to_door.z);
                }
                self.on_foot_speed_ms = 2.6;
                self.on_foot_walk_phase = (self.on_foot_walk_phase + dt * 7.5) % std::f32::consts::TAU;
                self.on_foot_air_blend = 0.0;
            }
            PlayerMode::Sitting { seat_pos, seat_yaw, .. } => {
                // Allow standing up smoothly via WASD or Space while resting on a Dhaka park bench!
                let wants_move = self.input.throttle().abs() > 0.2 || self.input.steer().abs() > 0.2;
                let pressed_jump = self.input.take_just_pressed(InputState::KEY_DRIFT);
                if wants_move || pressed_jump {
                    let _ = self.world.player.stand_up();
                    let stand_dir = Vec3::new(seat_yaw.sin(), 0.0, seat_yaw.cos());
                    let cand = seat_pos + stand_dir * 0.90;
                    let gy = self.physics.sample_ground_height(cand, Some(self.player_rig.body));
                    let stand_pos = Vec3::new(cand.x, gy, cand.z);
                    self.on_foot_pos = stand_pos;
                    self.on_foot_visual_y = gy;
                    self.on_foot_yaw = seat_yaw;
                    self.character_rig.teleport(stand_pos, seat_yaw);
                } else {
                    self.on_foot_pos = seat_pos;
                    self.on_foot_visual_y = seat_pos.y;
                    self.on_foot_yaw = seat_yaw;
                    self.on_foot_speed_ms = 0.0;
                    self.on_foot_air_blend = 0.0;
                    self.world.player.tick_stamina(false, dt);
                    self.exploration_score += dt * 4.0;
                }
            }
            PlayerMode::OnFoot => {
                // Move relative to CinemaCameraRig's live 360-degree mouse-look / Q-G orbit yaw!
                let move_fwd = self.input.throttle();
                let move_right = self.input.steer();
                let cam_yaw = self.camera_rig.on_foot_camera_yaw();
                let cam_fwd = Vec3::new(cam_yaw.sin(), 0.0, cam_yaw.cos());
                let cam_right = Vec3::new(-cam_fwd.z, 0.0, cam_fwd.x);
                let wish = cam_fwd * move_fwd + cam_right * move_right;
                let sprinting = self.input.is_down(InputState::KEY_BOOST) && self.world.player.stamina > 2.5;
                let jump_pressed = self.input.take_just_pressed(InputState::KEY_DRIFT);
                self.world.player.tick_stamina(sprinting && wish.length_squared() > 0.01, dt);

                let step = self.character_rig.step(&self.physics, wish, sprinting, jump_pressed, dt);
                self.on_foot_pos = step.feet_pos;
                self.on_foot_yaw = self.character_rig.yaw;
                self.on_foot_speed_ms += (step.horizontal_speed_ms - self.on_foot_speed_ms) * (dt * 14.0).min(1.0);

                // Smooth vertical visual damping so Rapier3D +0.16m footpath curb auto-steps feel silky!
                if step.grounded {
                    let y_rate = if step.stepped_up { 18.0 } else { 24.0 };
                    self.on_foot_visual_y += (step.feet_pos.y - self.on_foot_visual_y) * (dt * y_rate).min(1.0);
                    self.on_foot_air_blend += (0.0 - self.on_foot_air_blend) * (dt * 12.0).min(1.0);
                } else {
                    self.on_foot_visual_y = step.feet_pos.y;
                    self.on_foot_air_blend += (1.0 - self.on_foot_air_blend) * (dt * 10.0).min(1.0);
                }

                if step.grounded && self.on_foot_speed_ms > 0.25 {
                    let cadence = 2.05 + (self.on_foot_speed_ms / 6.75).clamp(0.0, 1.0) * 0.45;
                    self.on_foot_walk_phase =
                        (self.on_foot_walk_phase + dt * self.on_foot_speed_ms * cadence) % std::f32::consts::TAU;
                } else if step.grounded {
                    // Gently relax stride phase back to neutral standing pose when stopping
                    let nearest = if self.on_foot_walk_phase > std::f32::consts::PI {
                        std::f32::consts::TAU
                    } else {
                        0.0
                    };
                    self.on_foot_walk_phase += (nearest - self.on_foot_walk_phase) * (dt * 8.0).min(1.0);
                }
            }
            _ => {
                self.on_foot_pos = car_pos;
                self.on_foot_visual_y = car_pos.y;
                self.on_foot_speed_ms = 0.0;
                self.on_foot_air_blend = 0.0;
                // Consume stale Space presses while driving so exiting never triggers a phantom jump
                let _ = self.input.take_just_pressed(InputState::KEY_DRIFT);
            }
        }

        let active_focus_pos = if self.world.player.mode.is_in_vehicle() {
            car_pos
        } else {
            self.on_foot_pos
        };
        let moved_m = (active_focus_pos - self.last_car_pos).length().min(12.0);
        self.last_car_pos = active_focus_pos;
        if moved_m > 0.01 {
            let drift_mult = if is_driving_input && self.player_rig.telemetry.is_drifting { 2.0 } else { 1.0 };
            self.exploration_score += moved_m * 1.4 * drift_mult;
        }

        // O(1) Chunk Streaming Check follows active player position (driving OR walking on foot!)
        let delta = self.chunk_streamer.update(active_focus_pos, &mut self.world);
        if delta.has_changes() {
            for &unloaded in &delta.unloaded {
                self.road_graph.remove_chunk(unloaded);
            }
            Self::sync_ring0_physics_colliders(&mut self.physics, self.world.world_seed, &delta);
            self.rebuild_static_city_batches();
        }

        // Active rear GT wing & visual steering damping (pure state; GPU uploads run ONCE per frame in `sync_visuals`)
        let speed_ms = self.player_rig.telemetry.speed_ms;
        let target_wing_pitch = if self.player_rig.telemetry.is_braking && speed_ms > 14.0 {
            0.44_f32
        } else if wants_boost {
            -0.16_f32
        } else {
            ((speed_ms / 85.0) * 0.10).clamp(0.0, 0.10)
        };
        self.wing_pitch_rad += (target_wing_pitch - self.wing_pitch_rad) * (dt * 11.0).min(1.0);
        let target_wheel_steer = if is_driving_input { self.player_rig.telemetry.steer_visual } else { 0.0 };
        self.wheel_visual_steer_rad += (target_wheel_steer - self.wheel_visual_steer_rad) * (dt * 12.0).min(1.0);

        // Step 80 live biome-aware & forward-sightline-biased Dhaka traffic vehicles (IDM + 2/3/4-way signals!)
        let focus_fwd = if self.world.player.mode.is_in_vehicle() {
            (car_rot * Vec3::Z).normalize_or_zero()
        } else {
            let y = self.camera_rig.on_foot_camera_yaw();
            Vec3::new(y.sin(), 0.0, y.cos())
        };
        self.traffic.tick_with_heading(
            dt,
            &self.world,
            &mut self.road_graph,
            car_pos,
            active_focus_pos,
            focus_fwd,
        );
        self.crowd.tick_with_heading(
            dt,
            &mut self.road_graph,
            car_pos,
            active_focus_pos,
            focus_fwd,
        );
        if let Some((push_n, pen, _kind)) = self.traffic.check_player_bump(car_pos, 1.55) {
            self.player_rig
                .apply_impulse(&mut self.physics, push_n * (3400.0 + pen * 1600.0));
        }

        // Dual-Mode Cinema Camera Rig (Driving Chase/Wide/Hood/Cockpit/Drone <-> On-Foot Orbit + Rapier3D Wall Pull-In!)
        let seated_in_car = self.world.player.mode.is_in_vehicle();
        let (pointer_dx, pointer_dy) = self.input.consume_pointer_delta();
        let orbit_key_delta = (if self.input.is_down(InputState::KEY_ORBIT_RIGHT) { 1.0 } else { 0.0 })
            - (if self.input.is_down(InputState::KEY_ORBIT_LEFT) { 1.0 } else { 0.0 });
        let cam_out = self.camera_rig.compute_desired(&CameraRigInput {
            dt,
            seated_in_car,
            car_pos,
            car_rot,
            car_speed_kmh: self.player_rig.telemetry.speed_kmh,
            car_is_boosting: wants_boost,
            car_steer_visual: self.wheel_visual_steer_rad,
            on_foot_pos: Vec3::new(self.on_foot_pos.x, self.on_foot_visual_y, self.on_foot_pos.z),
            on_foot_yaw: self.on_foot_yaw,
            on_foot_speed_ms: self.on_foot_speed_ms,
            pointer_dx,
            pointer_dy,
            orbit_key_delta,
            cycle_cam_pressed,
        });
        let (resolved_eye, cam_clipped) = if cam_out.allow_wall_pull_in {
            self.physics.resolve_camera_collision(
                cam_out.pivot,
                cam_out.desired_eye,
                0.26,
                0.95,
                Some(self.player_rig.body),
            )
        } else {
            (cam_out.desired_eye, false)
        };
        let (final_eye, final_target, final_up, final_fov) =
            self.camera_rig.finalize_with_collision(&cam_out, resolved_eye, cam_clipped, dt);
        self.cam_mode_label = cam_out.mode_label;
        self.camera.fov_y_rad = final_fov;
        self.camera.set_look_at(final_eye, final_target, final_up);
    }

    /// Uploads all dynamic GPU transforms & instanced batches ONCE per rendered frame (60 FPS Recovery:
    /// eliminates redundant per-substep WebGPU buffer writes & syncs live Red/Yellow/Green signal lights!).
    fn sync_visuals(&mut self) {
        let (car_pos, car_rot) = self.player_rig.current_pose(&self.physics);
        let seated_in_car = self.world.player.mode.is_in_vehicle();
        let active_focus_pos = if seated_in_car { car_pos } else { self.on_foot_pos };
        let wants_boost = seated_in_car && self.car_engine_running && self.player_rig.telemetry.is_boosting;

        let body_m = Mat4::from_rotation_translation(car_rot, car_pos);
        self.renderer.update_object_transform(self.player_car_obj, body_m);
        self.renderer.update_object_transform(self.player_car_carbon_obj, body_m);
        self.renderer.update_object_transform(
            self.player_car_wing_obj,
            body_m * Mat4::from_rotation_translation(
                Quat::from_rotation_x(self.wing_pitch_rad),
                Vec3::new(0.0, 1.07, -1.96),
            ),
        );
        self.renderer.update_object_transform(self.player_car_head_obj, body_m);
        self.renderer.update_object_transform(self.player_car_tail_obj, body_m);
        let head_color = if self.car_engine_running {
            [1.0, 0.96, 0.88, 2.8]
        } else {
            [0.32, 0.35, 0.40, 0.12]
        };
        self.renderer.update_object_appearance(self.player_car_head_obj, head_color, 0.05, 0.12, 0.0);
        let tail_color = if !self.car_engine_running {
            [0.26, 0.04, 0.06, 0.15]
        } else if wants_boost {
            [0.18, 0.96, 1.0, 4.6]
        } else if self.player_rig.telemetry.is_braking {
            [1.0, 0.06, 0.14, 5.0]
        } else {
            [1.0, 0.10, 0.18, 3.2]
        };
        self.renderer.update_object_appearance(self.player_car_tail_obj, tail_color, 0.08, 0.14, 0.0);

        let steer_hub_m = body_m
            * Mat4::from_rotation_translation(
                Quat::from_rotation_x(18.0_f32.to_radians())
                    * Quat::from_rotation_z(-self.wheel_visual_steer_rad * 2.4),
                Vec3::new(-0.35, 0.685, 0.24),
            );
        self.renderer.update_object_transform(self.player_cockpit_obj, body_m);
        self.renderer.update_object_transform(self.player_wheel_obj, steer_hub_m);
        self.renderer.update_object_transform(self.player_driver_obj, body_m);
        self.renderer.update_object_transform(self.player_hands_obj, steer_hub_m);
        let in_cockpit_cam = self.camera_rig.is_cockpit_view(seated_in_car);
        self.renderer.set_object_visible(self.player_driver_obj, seated_in_car && !in_cockpit_cam);
        self.renderer.set_object_visible(self.player_hands_obj, seated_in_car);

        let show_on_foot = !seated_in_car;
        for obj in [
            self.player_torso_obj,
            self.player_arm_l_obj,
            self.player_arm_r_obj,
            self.player_leg_l_obj,
            self.player_leg_r_obj,
        ] {
            self.renderer.set_object_visible(obj, show_on_foot);
        }
        if show_on_foot {
            const HIP_Y: f32 = 0.88;
            const HIP_X: f32 = 0.108;
            const SHOULDER_DY: f32 = 1.365 - HIP_Y;
            const SHOULDER_X: f32 = 0.208;
            const SHOULDER_Z: f32 = -0.012;

            let move_ratio = (self.on_foot_speed_ms / 6.75).clamp(0.0, 1.0);
            let walk_amp = (self.on_foot_speed_ms / 3.35).clamp(0.0, 1.0) * 0.50 + move_ratio * 0.34;
            let stride = self.on_foot_walk_phase.sin() * walk_amp * (1.0 - self.on_foot_air_blend);
            let idle_breath = (self.world.elapsed_sec * 2.1).sin() * 0.008 * (1.0 - move_ratio);
            let stride_bob = (self.on_foot_walk_phase.sin().abs() * 0.042 * (self.on_foot_speed_ms / 4.5).clamp(0.0, 1.0))
                * (1.0 - self.on_foot_air_blend);

            let root_pos = Vec3::new(self.on_foot_pos.x, self.on_foot_visual_y, self.on_foot_pos.z);
            let root_m = Mat4::from_rotation_translation(Quat::from_rotation_y(self.on_foot_yaw), root_pos);

            let (torso_m, leg_l_m, leg_r_m, arm_l_m, arm_r_m) = if self.world.player.mode.is_sitting() {
                let calm_breath = (self.world.elapsed_sec * 1.45).sin() * 0.008;
                let seat_hip_y = 0.56;
                let torso = root_m
                    * Mat4::from_rotation_translation(
                        Quat::from_rotation_x(-0.14),
                        Vec3::new(0.0, seat_hip_y + calm_breath, 0.04),
                    );
                let leg_l = root_m
                    * Mat4::from_rotation_translation(
                        Quat::from_rotation_x(-1.30),
                        Vec3::new(HIP_X + 0.02, seat_hip_y - 0.02, 0.08),
                    );
                let leg_r = root_m
                    * Mat4::from_rotation_translation(
                        Quat::from_rotation_x(-1.24),
                        Vec3::new(-HIP_X - 0.02, seat_hip_y - 0.02, 0.08),
                    );
                let arm_l = torso
                    * Mat4::from_rotation_translation(
                        Quat::from_rotation_x(-0.54) * Quat::from_rotation_z(0.08),
                        Vec3::new(SHOULDER_X, SHOULDER_DY, SHOULDER_Z),
                    );
                let arm_r = torso
                    * Mat4::from_rotation_translation(
                        Quat::from_rotation_x(-0.50) * Quat::from_rotation_z(-0.08),
                        Vec3::new(-SHOULDER_X, SHOULDER_DY, SHOULDER_Z),
                    );
                (torso, leg_l, leg_r, arm_l, arm_r)
            } else {
                let lean_x = move_ratio * 0.19 + self.on_foot_air_blend * 0.10;
                let twist_y = -stride * 0.14;
                let torso = root_m
                    * Mat4::from_rotation_translation(
                        Quat::from_rotation_y(twist_y) * Quat::from_rotation_x(lean_x),
                        Vec3::new(0.0, HIP_Y + stride_bob + idle_breath, 0.0),
                    );

                let leg_l_pitch = -stride * (1.0 - self.on_foot_air_blend) + (-0.36) * self.on_foot_air_blend;
                let leg_r_pitch = stride * (1.0 - self.on_foot_air_blend) + 0.24 * self.on_foot_air_blend;
                let arm_l_pitch = stride * 0.84 * (1.0 - self.on_foot_air_blend) + (-0.42) * self.on_foot_air_blend;
                let arm_r_pitch = -stride * 0.84 * (1.0 - self.on_foot_air_blend) + (-0.28) * self.on_foot_air_blend;
                let arm_idle_roll = 0.045 + idle_breath * 1.4 + self.on_foot_air_blend * 0.14;

                let leg_l = root_m
                    * Mat4::from_rotation_translation(
                        Quat::from_rotation_x(leg_l_pitch),
                        Vec3::new(HIP_X, HIP_Y + stride_bob * 0.45, 0.0),
                    );
                let leg_r = root_m
                    * Mat4::from_rotation_translation(
                        Quat::from_rotation_x(leg_r_pitch),
                        Vec3::new(-HIP_X, HIP_Y + stride_bob * 0.45, 0.0),
                    );
                let arm_l = torso
                    * Mat4::from_rotation_translation(
                        Quat::from_rotation_x(arm_l_pitch) * Quat::from_rotation_z(arm_idle_roll),
                        Vec3::new(SHOULDER_X, SHOULDER_DY, SHOULDER_Z),
                    );
                let arm_r = torso
                    * Mat4::from_rotation_translation(
                        Quat::from_rotation_x(arm_r_pitch) * Quat::from_rotation_z(-arm_idle_roll),
                        Vec3::new(-SHOULDER_X, SHOULDER_DY, SHOULDER_Z),
                    );
                (torso, leg_l, leg_r, arm_l, arm_r)
            };

            self.renderer.update_object_transform(self.player_torso_obj, torso_m);
            self.renderer.update_object_transform(self.player_arm_l_obj, arm_l_m);
            self.renderer.update_object_transform(self.player_arm_r_obj, arm_r_m);
            self.renderer.update_object_transform(self.player_leg_l_obj, leg_l_m);
            self.renderer.update_object_transform(self.player_leg_r_obj, leg_r_m);
        }
        self.renderer.update_object_transform(self.player_car_glass_obj, body_m);

        let mut tire_insts = [InstanceRaw::from_matrix(Mat4::IDENTITY, [0.09, 0.095, 0.105, 0.0]); 4];
        let mut rim_insts = [InstanceRaw::from_matrix(Mat4::IDENTITY, [0.82, 0.84, 0.88, 0.0]); 4];
        for (i, w) in self.player_rig.wheels.iter().enumerate() {
            let steer_q = Quat::from_rotation_y(w.steer_rad);
            let spin_q = if w.local_offset.x < 0.0 {
                Quat::from_rotation_y(std::f32::consts::PI) * Quat::from_rotation_x(-w.spin_rad)
            } else {
                Quat::from_rotation_x(w.spin_rad)
            };
            let wm = body_m * Mat4::from_rotation_translation(steer_q * spin_q, w.local_offset);
            tire_insts[i] = InstanceRaw::from_matrix(wm, [0.09, 0.095, 0.105, 0.0]);
            rim_insts[i] = InstanceRaw::from_matrix(wm, [0.82, 0.84, 0.88, 0.0]);
        }
        self.renderer.update_instanced_batch(self.player_tire_batch, &tire_insts);
        self.renderer.update_instanced_batch(self.player_rim_batch, &rim_insts);

        let fwd = (car_rot * Vec3::Z).normalize_or_zero();
        self.renderer.set_car_shadow(car_pos, fwd.x.atan2(fwd.z));

        // Upload live traffic, living Mode 17.0 citizens, circling sky birds, and live Traffic Signal states ONCE per frame!
        self.upload_live_traffic_batches(active_focus_pos);
        self.upload_live_crowd_batches(active_focus_pos);

        self.bird_instances.clear();
        for (_e, (xf, mesh, _bird)) in self.world.ecs.query::<(&Transform, &InstancedMeshRef, &BirdComp)>().iter() {
            self.bird_instances.push(InstanceRaw::from_matrix(xf.matrix(), mesh.tint_emissive));
        }
        self.renderer.update_instanced_batch(self.bird_batch, &self.bird_instances);

        // Live Phase-Synced Traffic Signal Lights (`1.0` = Red, `2.0` = Yellow, `3.0` = Green — ONLY active bulb glows!)
        self.signal_instances.clear();
        for (_e, (xf, sig)) in self.world.ecs.query::<(&Transform, &TrafficSignalComp)>().iter() {
            let sig_code = match sig.phase {
                SignalPhase::NorthSouthGreen => 3.0_f32,
                SignalPhase::NorthSouthYellow => 2.0_f32,
                SignalPhase::EastWestGreen | SignalPhase::EastWestYellow => 1.0_f32,
            };
            self.signal_instances
                .push(InstanceRaw::from_matrix(xf.matrix(), [1.0, 1.0, 1.0, sig_code]));
        }
        let sig_shad = self.signal_instances.len() as u32;
        self.renderer.update_instanced_batch_with_shadow_count(
            self.signal_pole_batch,
            &self.signal_instances,
            sig_shad,
        );
    }

    fn frame(&mut self, ts_ms: f64) {
        if self.destroyed {
            return;
        }
        let raw_dt = ((ts_ms - self.last_ts_ms) / 1000.0) as f32;
        self.last_ts_ms = ts_ms;

        if !self.paused {
            let steps = self.pacer.advance(raw_dt.max(0.001));
            if let Some(new_scale) = self.pacer.take_scale_update() {
                self.renderer.set_render_scale(new_scale);
            }
            for _ in 0..steps {
                let dt = self.pacer.fixed_dt;
                self.tick(dt);
            }
            self.sync_visuals();
        }

        let (car_pos, car_rot) = self.player_rig.current_pose(&self.physics);
        let car_fwd = (car_rot * Vec3::Z).normalize_or_zero();
        let car_right = (car_rot * (-Vec3::X)).normalize_or_zero();
        let car_up = (car_rot * Vec3::Y).normalize_or_zero();
        let spot_dir = (car_fwd - car_up * 0.10).normalize_or_zero();
        let head_l = car_pos + car_fwd * 2.32 - car_right * 0.64 + car_up * 0.56;
        let head_r = car_pos + car_fwd * 2.32 + car_right * 0.64 + car_up * 0.56;
        let tail_pos = car_pos - car_fwd * 2.65 + car_up * 0.85;
        let night_fac = self.world.clock.night_lights_factor();
        let night_boost = 0.55 + night_fac * 1.35;
        let mut dynamic_lights = Vec::with_capacity(8);

        // 60 FPS Recovery: Cull invisible daytime headlight cones & streetlamps during bright sunlit hours!
        // Saves ~10 MILLION per-pixel dynamic light evaluations per frame in daylight while keeping dusk/night dramatic!
        if self.car_engine_running {
            if night_fac > 0.12 {
                dynamic_lights.push(DynamicLight::spot(
                    head_l,
                    (spot_dir - car_right * 0.04).normalize(),
                    [0.95, 0.97, 1.05],
                    125.0 * night_boost,
                    72.0,
                    0.22,
                    0.56,
                ));
                dynamic_lights.push(DynamicLight::spot(
                    head_r,
                    (spot_dir + car_right * 0.04).normalize(),
                    [0.95, 0.97, 1.05],
                    125.0 * night_boost,
                    72.0,
                    0.22,
                    0.56,
                ));
            }
            if night_fac > 0.10 || self.player_rig.telemetry.is_braking || self.player_rig.telemetry.is_boosting {
                dynamic_lights.push(DynamicLight::point(
                    tail_pos,
                    if self.player_rig.telemetry.is_boosting {
                        [0.14, 0.96, 1.0]
                    } else {
                        [1.0, 0.10, 0.18]
                    },
                    if self.player_rig.telemetry.is_braking { 64.0 } else { 28.0 },
                    22.0,
                ));
            }
        }

        let light_focus = if self.world.player.mode.is_in_vehicle() {
            car_pos
        } else {
            self.on_foot_pos
        };
        // Stream nearest Ring-0 Dhaka LED streetlamps ONLY at dusk/night (`night_fac > 0.12`, capped at 8 total lights!)
        if night_fac > 0.12 {
            let lamp_scale = (night_fac - 0.10).clamp(0.0, 1.0) * 1.35;
            let max_lamps = 8usize.saturating_sub(dynamic_lights.len());
            let mut nearby: Vec<(f32, Vec3, [f32; 3], f32, f32)> = self
                .ring0_street_lights
                .iter()
                .filter_map(|&(pos, col, intensity, range)| {
                    let d2 = pos.distance_squared(light_focus);
                    if d2 < 88.0 * 88.0 {
                        Some((d2, pos, col, intensity * lamp_scale, range))
                    } else {
                        None
                    }
                })
                .collect();
            nearby.sort_by(|a, b| a.0.total_cmp(&b.0));
            for &(_, pos, col, intensity, range) in nearby.iter().take(max_lamps) {
                dynamic_lights.push(DynamicLight::point(pos, col, intensity, range));
            }
        }
        self.renderer.set_dynamic_lights(&dynamic_lights);
        self.renderer.render(&self.camera, self.world.elapsed_sec, [0.0, 0.90, 1.0], light_focus + Vec3::Y * 4.0);

        if ts_ms - self.last_telemetry_ms >= 100.0 {
            self.last_telemetry_ms = ts_ms;
            let c = self.chunk_streamer.current_center.unwrap_or_default();
            let obj = js_sys::Object::new();
            let fps = self.pacer.rolling_fps();
            let frame_ms = ((self.pacer.rolling_frame_ms() as f64) * 10.0).round() / 10.0;
            let cam_label = self.cam_mode_label;
            let _ = js_sys::Reflect::set(&obj, &"fps".into(), &JsValue::from(fps));
            let _ = js_sys::Reflect::set(&obj, &"frameTimeMs".into(), &JsValue::from(frame_ms));
            let _ = js_sys::Reflect::set(&obj, &"score".into(), &JsValue::from(self.exploration_score.round() as u32));
            let shown_speed_kmh = if self.world.player.mode == PlayerMode::OnFoot {
                (self.on_foot_speed_ms * 3.6).round() as u32
            } else {
                self.player_rig.telemetry.speed_kmh.round() as u32
            };
            let _ = js_sys::Reflect::set(&obj, &"speedKmh".into(), &JsValue::from(shown_speed_kmh));
            let _ = js_sys::Reflect::set(&obj, &"rpm".into(), &JsValue::from(self.player_rig.telemetry.rpm.round() as u32));
            let _ = js_sys::Reflect::set(&obj, &"gear".into(), &JsValue::from(self.player_rig.telemetry.gear as i32));
            let _ = js_sys::Reflect::set(&obj, &"nitroPct".into(), &JsValue::from(self.nitro_pct.round() as u32));
            let _ = js_sys::Reflect::set(&obj, &"isBoosting".into(), &JsValue::from(self.player_rig.telemetry.is_boosting));
            let _ = js_sys::Reflect::set(&obj, &"isDrifting".into(), &JsValue::from(self.player_rig.telemetry.is_drifting));
            let _ = js_sys::Reflect::set(
                &obj,
                &"driftAngleDeg".into(),
                &JsValue::from(self.player_rig.telemetry.slip_angle.to_degrees().abs().round() as u32),
            );
            let _ = js_sys::Reflect::set(
                &obj,
                &"lateralG".into(),
                &JsValue::from(((self.player_rig.telemetry.lateral_g as f64) * 10.0).round() / 10.0),
            );
            let _ = js_sys::Reflect::set(
                &obj,
                &"longG".into(),
                &JsValue::from(((self.player_rig.telemetry.long_g as f64) * 10.0).round() / 10.0),
            );
            let _ = js_sys::Reflect::set(&obj, &"onCurb".into(), &JsValue::from(self.player_rig.telemetry.on_curb));
            let _ = js_sys::Reflect::set(&obj, &"onPuddle".into(), &JsValue::from(self.player_rig.telemetry.on_puddle));
            let _ = js_sys::Reflect::set(&obj, &"cameraMode".into(), &JsValue::from_str(cam_label));
            let _ = js_sys::Reflect::set(
                &obj,
                &"renderScale".into(),
                &JsValue::from(((self.renderer.active_render_scale() as f64) * 100.0).round() / 100.0),
            );
            let _ = js_sys::Reflect::set(&obj, &"ecsEntities".into(), &JsValue::from(self.world.entity_count()));
            let _ = js_sys::Reflect::set(&obj, &"drawCalls".into(), &JsValue::from(self.renderer.last_draw_calls()));
            let _ = js_sys::Reflect::set(&obj, &"activeChunks".into(), &JsValue::from(self.world.active_chunk_count() as u32));
            let _ = js_sys::Reflect::set(&obj, &"physicsChunks".into(), &JsValue::from(self.physics.active_physics_chunk_count() as u32));
            let _ = js_sys::Reflect::set(&obj, &"chunkX".into(), &JsValue::from(c.cx));
            let _ = js_sys::Reflect::set(&obj, &"chunkZ".into(), &JsValue::from(c.cz));
            let _ = js_sys::Reflect::set(&obj, &"district".into(), &JsValue::from_str(self.chunk_streamer.current_district().label()));
            let cur_road = self.road_graph.get_or_generate(c);
            let inter_label = cur_road.kind.label();
            let lane_cnt = cur_road.lanes.len() as u32;
            let _ = js_sys::Reflect::set(&obj, &"intersectionKind".into(), &JsValue::from_str(inter_label));
            let _ = js_sys::Reflect::set(&obj, &"roadLanes".into(), &JsValue::from(lane_cnt));
            let _ = js_sys::Reflect::set(&obj, &"playerMode".into(), &JsValue::from_str(self.world.player.mode.label()));
            let _ = js_sys::Reflect::set(&obj, &"engineRunning".into(), &JsValue::from(self.car_engine_running));
            let prompt: &str = if !self.hint_msg.is_empty() {
                self.hint_msg
            } else {
                match self.world.player.mode {
                    PlayerMode::Driving { engine_running: false, .. } => {
                        "ENGINE OFF — Press I to Start Ignition • Press F to Exit Car"
                    }
                    PlayerMode::OnFoot | PlayerMode::Sitting { .. } => self.nearby_prompt,
                    _ => "",
                }
            };
            if !prompt.is_empty() {
                let _ = js_sys::Reflect::set(&obj, &"contextPrompt".into(), &JsValue::from_str(prompt));
            }
            let _ = js_sys::Reflect::set(&obj, &"staminaPct".into(), &JsValue::from(self.world.player.stamina.round() as u32));
            let _ = js_sys::Reflect::set(&obj, &"interactionCount".into(), &JsValue::from(self.interactions_done));
            let _ = js_sys::Reflect::set(&obj, &"activeTraffic".into(), &JsValue::from(self.traffic.active_count() as u32));
            let _ = js_sys::Reflect::set(&obj, &"activeCitizens".into(), &JsValue::from(self.crowd.active_count() as u32));
            let _ = js_sys::Reflect::set(&obj, &"waitingTraffic".into(), &JsValue::from(self.traffic.waiting_at_signal_count() as u32));
            let _ = js_sys::Reflect::set(&obj, &"wantedStars".into(), &JsValue::from(self.world.player.wanted.stars as u32));
            let _ = js_sys::Reflect::set(&obj, &"radioStation".into(), &JsValue::from_str(self.world.player.radio.display_name()));
            let _ = js_sys::Reflect::set(&obj, &"weather".into(), &JsValue::from_str(self.world.weather.current.label()));
            let _ = js_sys::Reflect::set(&obj, &"timeOfDay".into(), &JsValue::from((self.world.clock.time_of_day_hours * 100.0).round() / 100.0));
            let _ = js_sys::Reflect::set(&obj, &"walletBdt".into(), &JsValue::from(self.world.player.wallet_bdt));
            let _ = js_sys::Reflect::set(&obj, &"backend".into(), &JsValue::from_str(self.renderer.backend_label));
            let _ = js_sys::Reflect::set(&obj, &"state".into(), &JsValue::from_str(if self.paused { "paused" } else { "playing" }));
            emit_event(&self.on_event, "TELEMETRY", obj.into());
        }
    }

    fn upload_named_texture(&mut self, mat_name: &str, slot_name: &str, w: u32, h: u32, rgba: &[u8]) {
        let slot = match slot_name {
            "albedo" => MaterialTextureSlot::Albedo,
            "normal" => MaterialTextureSlot::Normal,
            "orm" => MaterialTextureSlot::Orm,
            "emissive" => MaterialTextureSlot::Emissive,
            _ => return,
        };
        match mat_name {
            "meadow_grass" => {
                let _ = self.renderer.upload_material_texture(self.mat_ground, slot, w, h, rgba);
            }
            "asphalt_wet" => {
                let _ = self.renderer.upload_material_texture(self.mat_asphalt, slot, w, h, rgba);
            }
            "dhaka_buildings" => {
                let _ = self.renderer.upload_material_texture(self.mat_building, slot, w, h, rgba);
            }
            "dhaka_world_buildings" => {
                let _ = self.renderer.upload_material_texture(self.mat_world_buildings, slot, w, h, rgba);
            }
            "dhaka_street_life" => {
                let _ = self.renderer.upload_material_texture(self.mat_street_life, slot, w, h, rgba);
                let _ = self.renderer.upload_material_texture(self.mat_banner, slot, w, h, rgba);
            }
            "dhaka_nature_hd" => {
                let _ = self.renderer.upload_material_texture(self.mat_foliage, slot, w, h, rgba);
                let _ = self.renderer.upload_material_texture(self.mat_nature_solid, slot, w, h, rgba);
                let _ = self.renderer.upload_material_texture(self.mat_mountain, slot, w, h, rgba);
                let _ = self.renderer.upload_material_texture(self.mat_sky_bird, slot, w, h, rgba);
            }
            "dhaka_parks" => {
                let _ = self.renderer.upload_material_texture(self.mat_parks, slot, w, h, rgba);
            }
            "dhaka_cockpit" => {
                let _ = self.renderer.upload_material_texture(self.mat_cockpit, slot, w, h, rgba);
            }
            "dhaka_vehicles" => {
                let _ = self.renderer.upload_material_texture(self.mat_vehicles, slot, w, h, rgba);
            }
            "dhaka_citizens" => {
                let _ = self.renderer.upload_material_texture(self.mat_citizens, slot, w, h, rgba);
            }
            "concrete_gantry" => {
                let _ = self.renderer.upload_material_texture(self.mat_footpath, slot, w, h, rgba);
                let _ = self.renderer.upload_material_texture(self.mat_urban_ground, slot, w, h, rgba);
            }
            "car_paint" => {
                let _ = self.renderer.upload_material_texture(self.mat_car_paint, slot, w, h, rgba);
            }
            "car_carbon" => {
                let _ = self.renderer.upload_material_texture(self.mat_car_carbon, slot, w, h, rgba);
            }
            _ => {}
        }
    }

    /// Decodes a streamed Blender 5.3 `.glb` pack (`vx09_hypercar.glb`, `dhaka_buildings.glb`,
    /// `dhaka_street_life.glb`) and hot-swaps every matching modular mesh slot with zero frame drops!
    fn load_glb_pack(&mut self, _asset_name: &str, bytes: &[u8]) -> u32 {
        let Ok(scene) = load_glb_scene(bytes) else {
            return 0;
        };
        let mut swapped = 0u32;
        for node in &scene.nodes {
            if node.is_collider {
                continue;
            }
            let Some(m_idx) = node.mesh_index else {
                continue;
            };
            let Some(glb_mesh) = scene.meshes.get(m_idx) else {
                continue;
            };
            let target_slot = match node.name.as_str() {
                "Chassis" => Some(self.mesh_car_chassis),
                "Canopy_Glass" => Some(self.mesh_car_glass),
                "Carbon_Aero" => Some(self.mesh_car_carbon),
                "Active_Wing" => Some(self.mesh_car_wing),
                "Headlights" => Some(self.mesh_car_headlights),
                "Taillights" => Some(self.mesh_car_taillights),
                "Tire" => Some(self.mesh_car_tire),
                "Rim" => Some(self.mesh_car_rim),
                "Car_Interior_Cockpit" => Some(self.mesh_cockpit),
                "Steering_Wheel" => Some(self.mesh_steering_wheel),
                "Seated_Driver_Body" => Some(self.mesh_driver_body),
                "Seated_Driver_Hands" => Some(self.mesh_driver_hands),
                "Player_Torso_Head" => Some(self.mesh_player_torso),
                "Player_Arm_L" => Some(self.mesh_player_arm_l),
                "Player_Arm_R" => Some(self.mesh_player_arm_r),
                "Player_Leg_L" => Some(self.mesh_player_leg_l),
                "Player_Leg_R" => Some(self.mesh_player_leg_r),
                "Dhaka_Apartment" => Some(self.mesh_apartment),
                "Shopping_Mall" => Some(self.mesh_mall),
                "Mall_Atrium_Glass" => Some(self.mesh_mall_glass),
                "Corner_Shop_Large" => Some(self.mesh_shop_large),
                "Corner_Shop_Small" => Some(self.mesh_shop_small),
                "Dhaka_Police_Thana" => Some(self.mesh_police_station),
                "Dhaka_Clock_Tower" => Some(self.mesh_clock_tower),
                // World Expansion W3 High-Detail Architecture Pack (`dhaka_world_buildings.glb`)
                "Town_Glass_Skyscraper" => Some(self.mesh_town_skyscraper),
                "Town_Terrace_Midrise" => Some(self.mesh_town_midrise),
                "Market_Haat_Arcade" => Some(self.mesh_market_arcade),
                "Heritage_Mosque_Landmark" => Some(self.mesh_heritage_mosque),
                "Village_Tin_Bari" => Some(self.mesh_village_tin_bari),
                "Village_Bamboo_Cottage" => Some(self.mesh_village_cottage),
                "Field_Farmhouse_Barn" => Some(self.mesh_field_farmhouse),
                "Beach_Resort_Cabana" => Some(self.mesh_beach_cabana),
                "Pan_Tea_Stall" => Some(self.mesh_pan_stall),
                "Street_Food_Cart" => Some(self.mesh_food_cart),
                "Roadside_Billboard" => Some(self.mesh_billboard),
                "Roadside_Banner" => Some(self.mesh_banner),
                "Park_Bench" => Some(self.mesh_bench),
                "Traffic_Signal_Pole" => Some(self.mesh_signal_pole),
                // HD Organic Nature, 3D Mountains, Coastal Boats & Sculpted Sky Birds (`dhaka_nature_hd.glb`)
                "Tree_Krishnachura_HD" => Some(self.mesh_tree_krishnachura),
                "Tree_Mango_Banyan_HD" => Some(self.mesh_tree_banyan),
                "Tree_Coconut_Palm_HD" => Some(self.mesh_tree_palm),
                "Tree_Jungle_Canopy_HD" => Some(self.mesh_tree_jungle_canopy),
                "Jungle_Bamboo_Grove" => Some(self.mesh_bamboo_grove),
                "Field_Banana_Shrub_Cluster" => Some(self.mesh_banana_shrub),
                "Mountain_Peak_Ridge" => Some(self.mesh_mountain_peak),
                "Coastal_Beach_Boat_Props" => Some(self.mesh_beach_boat),
                "Bird_Sky_Flock" => Some(self.mesh_sky_bird),
                "Football_Goalpost" => Some(self.mesh_goalpost),
                "Cricket_Pitch_Set" => Some(self.mesh_cricket_pitch),
                "Park_Boundary_Wall" => Some(self.mesh_park_wall),
                "Park_Gazebo" => Some(self.mesh_park_gazebo),
                "Boulevard_Median_Island" => Some(self.mesh_boulevard_median),
                "Dhaka_Utility_Pole" => Some(self.mesh_utility_pole),
                "Bus_Stop_Shelter" => Some(self.mesh_bus_shelter),
                "Vehicle_Cng_Auto" => Some(self.mesh_veh_cng),
                "Vehicle_Cycle_Rickshaw" => Some(self.mesh_veh_rickshaw),
                "Vehicle_City_Bus" => Some(self.mesh_veh_bus),
                "Vehicle_Police_Suv" => Some(self.mesh_veh_police_suv),
                "Vehicle_City_Sedan" => Some(self.mesh_veh_sedan),
                "Vehicle_Hatchback" => Some(self.mesh_veh_hatchback),
                "Vehicle_Bicycle" => Some(self.mesh_veh_bicycle),
                "Vehicle_Motorbike" => Some(self.mesh_veh_motorbike),
                "Vehicle_Microbus" => Some(self.mesh_veh_microbus),
                // World Expansion W5 Living Bangladeshi Citizens (`dhaka_citizens.glb`)
                "Citizen_Urban_Walker" => Some(self.mesh_citizen_urban),
                "Citizen_Traditional_Local" => Some(self.mesh_citizen_traditional),
                "Citizen_Market_Vendor" => Some(self.mesh_citizen_vendor),
                "Citizen_Field_Youth" => Some(self.mesh_citizen_youth),
                _ => None,
            };
            let Some(slot) = target_slot else {
                continue;
            };
            let mut merged = MeshData::default();
            for prim in &glb_mesh.primitives {
                let part = MeshData::from_glb_primitive(prim);
                merged.push_transformed(&part, Mat4::IDENTITY);
            }
            if !merged.vertices.is_empty() && !merged.indices.is_empty() {
                self.renderer.replace_mesh(slot, &merged);
                swapped += 1;
            }
        }
        swapped
    }

    fn restart(&mut self, new_seed: u64) {
        self.world.world_seed = new_seed;
        self.world.player.wanted.clear();
        let old_ring0: Vec<ChunkCoord> = self.chunk_streamer.loaded_chunks.keys().copied().collect();
        for c in old_ring0 {
            self.physics.remove_chunk_colliders((c.cx, c.cz));
        }
        self.chunk_streamer.reset(new_seed, &mut self.world);
        self.road_graph.clear(new_seed);
        self.traffic.reset(new_seed);
        self.crowd.reset(new_seed);

        let spawn_pos = ChunkCoord::new(0, 0).world_center() + Vec3::new(-4.0, 0.30, -3.2);
        let spawn_rot = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let delta = self.chunk_streamer.update(spawn_pos, &mut self.world);
        Self::sync_ring0_physics_colliders(&mut self.physics, new_seed, &delta);
        let spawn_fwd = (spawn_rot * Vec3::Z).normalize_or_zero();
        self.traffic.ensure_populated_with_heading(spawn_pos, spawn_fwd, &mut self.road_graph, true);
        self.crowd.ensure_populated_with_heading(spawn_pos, spawn_fwd, &mut self.road_graph, true);
        self.player_rig.reset(&mut self.physics, spawn_pos, spawn_rot);
        let fwd = (spawn_rot * Vec3::Z).normalize_or_zero();
        let reset_eye = spawn_pos - fwd * 7.2 + Vec3::Y * 2.45;
        let reset_target = spawn_pos + fwd * 7.5 + Vec3::Y * 1.05;
        self.camera_rig.reset(reset_eye, reset_target, std::f32::consts::FRAC_PI_2);
        self.cam_mode_label = "CHASE";
        self.nitro_pct = 100.0;
        self.exploration_score = 0.0;
        self.last_car_pos = spawn_pos;
        self.car_engine_running = true;
        self.on_foot_pos = spawn_pos;
        self.on_foot_visual_y = spawn_pos.y;
        self.on_foot_yaw = std::f32::consts::FRAC_PI_2;
        self.on_foot_speed_ms = 0.0;
        self.on_foot_air_blend = 0.0;
        self.character_rig.teleport(spawn_pos, std::f32::consts::FRAC_PI_2);
        self.hint_msg = "";
        self.hint_timer = 0.0;
        self.nearby_prompt = "";
        self.interact_cooldown_sec = 0.0;
        self.interactions_done = 0;
        self.world.player.wallet_bdt = 5_000;
        self.world.player.stamina = 100.0;
        self.world.player.mode = PlayerMode::Driving {
            vehicle: self.player_car_entity,
            engine_running: true,
        };
        for obj in [
            self.player_torso_obj,
            self.player_arm_l_obj,
            self.player_arm_r_obj,
            self.player_leg_l_obj,
            self.player_leg_r_obj,
        ] {
            self.renderer.set_object_visible(obj, false);
        }
        self.paused = false;
        self.last_ts_ms = now_ms();
        self.rebuild_static_city_batches();
        self.sync_visuals();
    }
}

#[wasm_bindgen]
pub async fn spielcade_init(
    canvas: JsValue,
    config: JsValue,
    on_event: Option<js_sys::Function>,
) -> Result<JsValue, JsValue> {
    let width = js_sys::Reflect::get(&config, &"width".into()).ok().and_then(|v| v.as_f64()).unwrap_or(1280.0) as u32;
    let height = js_sys::Reflect::get(&config, &"height".into()).ok().and_then(|v| v.as_f64()).unwrap_or(720.0) as u32;
    let dpr = js_sys::Reflect::get(&config, &"dpr".into()).ok().and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
    let seed = js_sys::Reflect::get(&config, &"runSeed".into()).ok().and_then(|v| v.as_f64()).unwrap_or(2026.0) as u64;

    let (phys_w, phys_h) = capped_backing_dimensions(width, height, dpr);

    let renderer = if let Some(offscreen) = canvas.dyn_ref::<web_sys::OffscreenCanvas>() {
        offscreen.set_width(phys_w);
        offscreen.set_height(phys_h);
        PbrRenderer::from_offscreen_canvas(offscreen.clone(), phys_w, phys_h).await
    } else if let Some(html_canvas) = canvas.dyn_ref::<web_sys::HtmlCanvasElement>() {
        html_canvas.set_width(phys_w);
        html_canvas.set_height(phys_h);
        PbrRenderer::from_html_canvas(html_canvas.clone(), phys_w, phys_h).await
    } else {
        return Err(JsValue::from_str("dhaka-horizon requires OffscreenCanvas or HtmlCanvasElement"));
    }
    .map_err(|e| JsValue::from_str(&e))?;

    let backend_label = renderer.backend_label;
    let app = Rc::new(RefCell::new(DhakaHorizonApp::build(renderer, phys_w, phys_h, seed, on_event)));
    ACTIVE_SANDBOX.with(|slot| *slot.borrow_mut() = Some(app.clone()));

    let raf_cell: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let raf_cell_clone = raf_cell.clone();
    let app_loop = app.clone();
    *raf_cell.borrow_mut() = Some(Closure::wrap(Box::new(move |ts: f64| {
        let alive = {
            let mut g = app_loop.borrow_mut();
            g.frame(ts);
            !g.destroyed
        };
        if alive {
            if let Some(cb) = raf_cell_clone.borrow().as_ref() {
                schedule_raf(cb);
            }
        } else {
            *raf_cell_clone.borrow_mut() = None;
        }
    }) as Box<dyn FnMut(f64)>));
    if let Some(cb) = raf_cell.borrow().as_ref() {
        schedule_raf(cb);
    }

    Ok(JsValue::from_str(backend_label))
}

#[wasm_bindgen]
pub fn spielcade_input_key(code: &str, pressed: bool) {
    ACTIVE_SANDBOX.with(|slot| {
        if let Some(app_rc) = slot.borrow().as_ref() {
            app_rc.borrow_mut().input.set_key_code(code, pressed);
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_input_pointer(dx: f32, dy: f32, _buttons: u32) {
    ACTIVE_SANDBOX.with(|slot| {
        if let Some(app_rc) = slot.borrow().as_ref() {
            let mut app = app_rc.borrow_mut();
            app.input.pointer_dx += dx;
            app.input.pointer_dy += dy;
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_input_gamepad(axes: &[f32], buttons: &[f32]) {
    ACTIVE_SANDBOX.with(|slot| {
        if let Some(app_rc) = slot.borrow().as_ref() {
            let mut app = app_rc.borrow_mut();
            let raw_steer = axes.first().copied().unwrap_or(0.0);
            let steer = if raw_steer.abs() < 0.12 { 0.0 } else { raw_steer };
            let rt = buttons.get(7).copied().unwrap_or(0.0);
            let lt = buttons.get(6).copied().unwrap_or(0.0);
            let drift = buttons.first().copied().unwrap_or(0.0) > 0.5
                || buttons.get(2).copied().unwrap_or(0.0) > 0.5;
            let boost = buttons.get(1).copied().unwrap_or(0.0) > 0.5
                || buttons.get(5).copied().unwrap_or(0.0) > 0.5;
            app.input.set_gamepad(steer, rt - lt, drift, boost);
            // Right analog stick -> silky twin-stick camera orbit!
            let rx = axes.get(2).copied().unwrap_or(0.0);
            let ry = axes.get(3).copied().unwrap_or(0.0);
            if rx.abs() > 0.14 {
                app.input.pointer_dx += rx * 11.0;
            }
            if ry.abs() > 0.14 {
                app.input.pointer_dy += ry * 8.0;
            }
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_resize(width: u32, height: u32, dpr: f32) {
    ACTIVE_SANDBOX.with(|slot| {
        if let Some(app_rc) = slot.borrow().as_ref() {
            let mut app = app_rc.borrow_mut();
            let (pw, ph) = capped_backing_dimensions(width, height, dpr);
            app.renderer.resize(pw, ph);
            app.camera.aspect = (pw as f32) / (ph.max(1) as f32);
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_pause() {
    ACTIVE_SANDBOX.with(|slot| {
        if let Some(app_rc) = slot.borrow().as_ref() {
            app_rc.borrow_mut().paused = true;
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_resume() {
    ACTIVE_SANDBOX.with(|slot| {
        if let Some(app_rc) = slot.borrow().as_ref() {
            let mut app = app_rc.borrow_mut();
            app.paused = false;
            app.last_ts_ms = now_ms();
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_restart(new_seed: u32) {
    ACTIVE_SANDBOX.with(|slot| {
        if let Some(app_rc) = slot.borrow().as_ref() {
            app_rc.borrow_mut().restart(new_seed as u64);
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_set_audio(_muted: bool, _volume: f32) {}

#[wasm_bindgen]
pub fn spielcade_load_save(_slot_key: &str, _payload: &str) {}

#[wasm_bindgen]
pub fn spielcade_upload_texture(mat_name: &str, slot_name: &str, w: u32, h: u32, rgba: &[u8]) {
    ACTIVE_SANDBOX.with(|slot| {
        if let Some(app_rc) = slot.borrow().as_ref() {
            app_rc.borrow_mut().upload_named_texture(mat_name, slot_name, w, h, rgba);
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_load_glb(asset_name: &str, bytes: &[u8]) -> u32 {
    ACTIVE_SANDBOX.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|app_rc| app_rc.borrow_mut().load_glb_pack(asset_name, bytes))
            .unwrap_or(0)
    })
}

#[wasm_bindgen]
pub fn spielcade_destroy() {
    ACTIVE_SANDBOX.with(|slot| {
        if let Some(app_rc) = slot.borrow_mut().take() {
            app_rc.borrow_mut().destroyed = true;
        }
    });
}
