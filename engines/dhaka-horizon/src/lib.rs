//! Dhaka Horizon — Spielcade Engine v3.0 Open-World Sandbox (Phase 0, Day 1 Core Bootstrap)
//!
//! Wires `spielcade-world` (`hecs` ECS, 128m chunk coordinates, 24h celestial clock, dynamic weather,
//! player mode / wanted / radio state) + `spielcade-physics` (120 Hz Rapier3D `VehicleRig`) +
//! `spielcade-engine` (WebGPU/WebGL2 PBR, 2-Cascade CSM, Split-Sum IBL & GPU Hardware Instancing).

use std::cell::RefCell;
use std::rc::Rc;

use glam::{Mat4, Quat, Vec3};
use spielcade_abi::InputState;
use spielcade_engine::{
    load_glb_scene,
    mesh::{build_cylinder, build_monolith_box, MeshData, PbrVertex},
    Camera, FramePacer, InstanceRaw, MaterialTextureSlot, MaterialUniforms, PbrRenderer,
};
use spielcade_physics::{PhysicsWorld, SurfaceMaterial, VehicleConfig, VehicleRig, PHYSICS_FIXED_DT};
use spielcade_world::{
    BirdComp, ChunkCoord, InteractableComp, InteractableKind, InstancedMeshRef, MeshClass,
    OpenWorldEcs, PlayerMode, SignalPhase, TrafficSignalComp, Transform, VehicleComp, Velocity,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

struct DhakaHorizonApp {
    renderer: PbrRenderer,
    camera: Camera,
    pacer: FramePacer,
    input: InputState,
    world: OpenWorldEcs,
    physics: PhysicsWorld,
    player_rig: VehicleRig,
    player_car_entity: hecs::Entity,

    // GPU scene handles (expanded dynamically in Phase 0 Day 2 & Phase 1)
    mat_asphalt: usize,
    mat_building: usize,
    mat_foliage: usize,
    mat_car_paint: usize,
    player_car_obj: usize,
    bird_batch: usize,
    bird_instances: Vec<InstanceRaw>,

    smooth_cam_eye: Vec3,
    smooth_cam_target: Vec3,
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

fn build_starter_ground_mesh(half_extent: f32) -> MeshData {
    let vertices = vec![
        PbrVertex::new([-half_extent, 0.0, -half_extent], [0.0, 1.0, 0.0], [0.0, 0.0], 1.0),
        PbrVertex::new([half_extent, 0.0, -half_extent], [0.0, 1.0, 0.0], [16.0, 0.0], 1.0),
        PbrVertex::new([half_extent, 0.0, half_extent], [0.0, 1.0, 0.0], [16.0, 16.0], 1.0),
        PbrVertex::new([-half_extent, 0.0, half_extent], [0.0, 1.0, 0.0], [0.0, 16.0], 1.0),
    ];
    let indices = vec![0, 3, 1, 1, 3, 2];
    let mut mesh = MeshData { vertices, indices };
    mesh.compute_tangents();
    mesh
}

impl DhakaHorizonApp {
    fn build(
        mut renderer: PbrRenderer,
        width: u32,
        height: u32,
        world_seed: u64,
        on_event: Option<js_sys::Function>,
    ) -> Self {
        renderer.set_fog_density(0.0018);
        renderer.set_sky_enabled(true);
        renderer.set_bloom_strength(0.32);

        // 1. Register core Dhaka Horizon PBR Material slots
        let mat_asphalt = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
                factors: [0.9, 1.0, 1.0, 0.35],
                emissive_flags: [1.0, 1.0, 1.0, 0.0],
            },
            [52, 54, 58, 255],
            [225, 118, 12, 255],
        );
        let mat_building = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.5, 1.5, 0.0, 0.0],
                factors: [1.0, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 7.0], // Architectural glass + concrete facade mode
            },
            [188, 180, 170, 255],
            [225, 148, 16, 255],
        );
        let mat_foliage = renderer.create_material_with_fallback(
            MaterialUniforms {
                uv_scale_offset: [1.0, 1.0, 0.0, 0.0],
                factors: [0.8, 1.0, 1.0, 0.0],
                emissive_flags: [1.0, 1.0, 1.0, 9.0],
            },
            [86, 134, 62, 255],
            [220, 205, 4, 255],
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

        // 2. Initialize deterministic `hecs` ECS Open-World & Rapier3D Physics starter block
        let mut world = OpenWorldEcs::new(world_seed);
        let mut physics = PhysicsWorld::new();
        let half = 128.0_f32;
        physics.add_static_trimesh(
            &[
                Vec3::new(-half, 0.0, -half),
                Vec3::new(-half, 0.0, half),
                Vec3::new(half, 0.0, half),
                Vec3::new(half, 0.0, -half),
            ],
            &[[0, 1, 2], [0, 2, 3]],
            vec![SurfaceMaterial::WetAsphalt, SurfaceMaterial::WetAsphalt],
            0.75,
            0.05,
        );

        let ground_m = renderer.upload_mesh(&build_starter_ground_mesh(half));
        let ground_obj = renderer.add_object_with_material(
            ground_m,
            mat_asphalt,
            Mat4::IDENTITY,
            [1.0, 1.0, 1.0, 0.0],
            1.0,
            1.0,
            0.0,
        );
        renderer.set_object_casts_shadow(ground_obj, false);

        // 3. Populate starter Chunk (0, 0) in `hecs` ECS (Dhaka apartments, Pan stalls, trees, signal & birds)
        let origin_chunk = ChunkCoord::new(0, 0);
        for side in [-1.0_f32, 1.0_f32] {
            for z_idx in -2..=2 {
                let z = (z_idx as f32) * 26.0;
                let b_pos = Vec3::new(side * 24.0, 10.0, z);
                world.spawn_in_chunk(
                    origin_chunk,
                    0,
                    (
                        Transform::from_pos(b_pos),
                        InstancedMeshRef::static_prop(
                            MeshClass::DhakaApartment,
                            [0.95, 0.92, 0.88, 0.0],
                            true,
                        ),
                    ),
                );
                let t_pos = Vec3::new(side * 14.5, 0.0, z + 10.0);
                world.spawn_in_chunk(
                    origin_chunk,
                    0,
                    (
                        Transform::from_pos(t_pos),
                        InstancedMeshRef::static_prop(
                            MeshClass::TreeKrishnachura,
                            [0.95, 0.98, 0.88, 0.0],
                            false,
                        ),
                    ),
                );
            }
        }
        // Roadside Pan/Tea Stall interactable + intersection traffic signal entity
        world.spawn_in_chunk(
            origin_chunk,
            0,
            (
                Transform::from_pos(Vec3::new(13.0, 1.4, 6.0)),
                InstancedMeshRef::static_prop(MeshClass::PanTeaStall, [0.95, 0.55, 0.22, 0.25], true),
                InteractableComp {
                    kind: InteractableKind::PanTeaStall,
                    cost_bdt: 20,
                    radius_m: 3.5,
                },
            ),
        );
        world.spawn_in_chunk(
            origin_chunk,
            0,
            (
                Transform::from_pos(Vec3::new(10.5, 4.5, 16.0)),
                TrafficSignalComp {
                    intersection_id: 1,
                    phase: SignalPhase::NorthSouthGreen,
                    timer_sec: 0.0,
                },
            ),
        );
        for b in 0..16u16 {
            world.spawn_in_chunk(
                origin_chunk,
                0,
                (
                    Transform::from_pos(Vec3::new((b as f32) * 3.0 - 24.0, 26.0, 0.0)),
                    Velocity::default(),
                    BirdComp {
                        flock_id: b,
                        wing_phase: (b as f32) * 0.13,
                        cruise_altitude: 24.0 + ((b % 4) as f32) * 4.5,
                        home_center: Vec3::ZERO,
                    },
                    InstancedMeshRef::static_prop(MeshClass::SkyBird, [0.15, 0.16, 0.18, 0.0], false),
                ),
            );
        }

        // Upload static ECS instanced batches from `OpenWorldEcs::collect_instanced_draws()`
        let buckets = world.collect_instanced_draws();
        let bldg_mesh = renderer.upload_mesh(&build_monolith_box(7.0, 10.0, 8.5));
        if let Some(draws) = buckets.get(&MeshClass::DhakaApartment) {
            let insts: Vec<InstanceRaw> = draws
                .iter()
                .map(|d| InstanceRaw::from_matrix(d.model, d.tint_emissive))
                .collect();
            renderer.add_instanced_batch(bldg_mesh, mat_building, 1.0, 1.0, 0.2, true, &insts);
        }
        let mut tree_mesh_data = MeshData::default();
        tree_mesh_data.push_transformed(&build_cylinder(0.32, 3.8, 6, false), Mat4::from_translation(Vec3::new(0.0, 1.9, 0.0)));
        tree_mesh_data.push_transformed(&build_cylinder(2.2, 5.2, 7, false), Mat4::from_translation(Vec3::new(0.0, 6.2, 0.0)));
        let tree_mesh = renderer.upload_mesh(&tree_mesh_data);
        if let Some(draws) = buckets.get(&MeshClass::TreeKrishnachura) {
            let insts: Vec<InstanceRaw> = draws
                .iter()
                .map(|d| InstanceRaw::from_matrix(d.model, d.tint_emissive))
                .collect();
            renderer.add_instanced_batch(tree_mesh, mat_foliage, 1.0, 1.0, 0.0, false, &insts);
        }
        let stall_mesh = renderer.upload_mesh(&build_monolith_box(1.8, 1.4, 1.4));
        if let Some(draws) = buckets.get(&MeshClass::PanTeaStall) {
            let insts: Vec<InstanceRaw> = draws
                .iter()
                .map(|d| InstanceRaw::from_matrix(d.model, d.tint_emissive))
                .collect();
            renderer.add_instanced_batch(stall_mesh, 0, 0.2, 0.6, 0.0, true, &insts);
        }

        let bird_mesh = renderer.upload_mesh(&build_monolith_box(0.55, 0.08, 0.24));
        let bird_instances: Vec<InstanceRaw> = buckets
            .get(&MeshClass::SkyBird)
            .map(|list| list.iter().map(|d| InstanceRaw::from_matrix(d.model, d.tint_emissive)).collect())
            .unwrap_or_default();
        let bird_batch = renderer.add_instanced_batch(bird_mesh, 0, 0.1, 0.7, 0.0, false, &bird_instances);

        // 4. Spawn Player Supercar in Rapier3D + `hecs` ECS
        let mut player_rig = VehicleRig::spawn(
            &mut physics,
            Vec3::new(0.0, 0.30, 0.0),
            Quat::IDENTITY,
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

        let car_mesh = renderer.upload_mesh(&build_monolith_box(1.0, 0.55, 2.25));
        let player_car_obj = renderer.add_object_with_material(
            car_mesh,
            mat_car_paint,
            Mat4::from_rotation_translation(car_rot, car_pos + Vec3::Y * 0.55),
            [0.86, 0.05, 0.06, 0.0],
            1.0,
            1.0,
            1.0,
        );

        let mut camera = Camera::new(width as f32 / height.max(1) as f32);
        camera.fov_y_rad = 55.0_f32.to_radians();
        camera.far = 1100.0;
        let init_eye = car_pos + Vec3::new(0.0, 2.4, -7.2);
        let init_target = car_pos + Vec3::new(0.0, 1.0, 7.0);
        camera.set_look_at(init_eye, init_target, Vec3::Y);

        let now = now_ms();
        Self {
            renderer,
            camera,
            pacer: FramePacer::new(60),
            input: InputState::default(),
            world,
            physics,
            player_rig,
            player_car_entity,
            mat_asphalt,
            mat_building,
            mat_foliage,
            mat_car_paint,
            player_car_obj,
            bird_batch,
            bird_instances,
            smooth_cam_eye: init_eye,
            smooth_cam_target: init_target,
            paused: false,
            destroyed: false,
            last_ts_ms: now,
            last_telemetry_ms: now,
            on_event,
        }
    }

    fn tick(&mut self, dt: f32) {
        // Handle open-world toggle keys (Ignition `I`, Radio `Tab`/`N`)
        if self.input.take_just_pressed(InputState::KEY_IGNITION) {
            if let PlayerMode::Driving { vehicle, engine_running } = self.world.player.mode {
                let next_on = !engine_running;
                self.world.player.mode = PlayerMode::Driving {
                    vehicle,
                    engine_running: next_on,
                };
                if let Ok(mut vc) = self.world.ecs.get::<&mut VehicleComp>(vehicle) {
                    vc.engine_running = next_on;
                }
            }
        }
        if self.input.take_just_pressed(InputState::KEY_RADIO_NEXT) {
            self.world.player.radio = self.world.player.radio.next();
        }

        self.world.tick_ambient_systems(dt);

        let engine_on = matches!(self.world.player.mode, PlayerMode::Driving { engine_running: true, .. });
        let boosting = engine_on && self.input.is_down(InputState::KEY_BOOST);
        for _ in 0..2 {
            self.player_rig.apply_forces(
                &mut self.physics,
                &self.input,
                boosting,
                !engine_on,
                PHYSICS_FIXED_DT,
            );
            self.physics.step_substep();
        }

        let (car_pos, car_rot) = self.player_rig.current_pose(&self.physics);
        if let Ok(mut xf) = self.world.ecs.get::<&mut Transform>(self.player_car_entity) {
            xf.pos = car_pos;
            xf.rot = car_rot;
        }
        self.renderer.update_object_transform(
            self.player_car_obj,
            Mat4::from_rotation_translation(car_rot, car_pos + Vec3::Y * 0.55),
        );
        let fwd = (car_rot * Vec3::Z).normalize_or_zero();
        self.renderer.set_car_shadow(car_pos, fwd.x.atan2(fwd.z));

        // Update GPU-instanced sky birds from `hecs` ECS
        self.bird_instances.clear();
        for (_e, (xf, mesh, _bird)) in self.world.ecs.query::<(&Transform, &InstancedMeshRef, &BirdComp)>().iter() {
            self.bird_instances.push(InstanceRaw::from_matrix(xf.matrix(), mesh.tint_emissive));
        }
        self.renderer.update_instanced_batch(self.bird_batch, &self.bird_instances);

        let desired_eye = car_pos - fwd * 7.2 + Vec3::Y * 2.45;
        let desired_target = car_pos + fwd * 7.5 + Vec3::Y * 1.05;
        self.smooth_cam_eye = self.smooth_cam_eye.lerp(desired_eye, (dt * 7.5).min(1.0));
        self.smooth_cam_target = self.smooth_cam_target.lerp(desired_target, (dt * 9.5).min(1.0));
        self.camera.set_look_at(self.smooth_cam_eye, self.smooth_cam_target, Vec3::Y);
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
        }

        let (car_pos, _) = self.player_rig.current_pose(&self.physics);
        self.renderer.render(&self.camera, self.world.elapsed_sec, [1.0, 0.58, 0.24], car_pos + Vec3::Y * 4.0);

        if ts_ms - self.last_telemetry_ms >= 100.0 {
            self.last_telemetry_ms = ts_ms;
            let obj = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&obj, &"fps".into(), &JsValue::from(self.pacer.rolling_fps()));
            let _ = js_sys::Reflect::set(&obj, &"speedKmh".into(), &JsValue::from(self.player_rig.telemetry.speed_kmh.round() as u32));
            let _ = js_sys::Reflect::set(&obj, &"rpm".into(), &JsValue::from(self.player_rig.telemetry.rpm.round() as u32));
            let _ = js_sys::Reflect::set(&obj, &"gear".into(), &JsValue::from(self.player_rig.telemetry.gear as i32));
            let _ = js_sys::Reflect::set(&obj, &"ecsEntities".into(), &JsValue::from(self.world.entity_count()));
            let _ = js_sys::Reflect::set(&obj, &"activeChunks".into(), &JsValue::from(self.world.active_chunk_count() as u32));
            let _ = js_sys::Reflect::set(&obj, &"playerMode".into(), &JsValue::from_str(self.world.player.mode.label()));
            let _ = js_sys::Reflect::set(&obj, &"wantedStars".into(), &JsValue::from(self.world.player.wanted.stars as u32));
            let _ = js_sys::Reflect::set(&obj, &"radioStation".into(), &JsValue::from_str(self.world.player.radio.display_name()));
            let _ = js_sys::Reflect::set(&obj, &"weather".into(), &JsValue::from_str(self.world.weather.current.label()));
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
        let target = match mat_name {
            "asphalt_wet" => Some(self.mat_asphalt),
            "concrete_gantry" => Some(self.mat_building),
            "meadow_grass" => Some(self.mat_foliage),
            "car_paint" => Some(self.mat_car_paint),
            _ => None,
        };
        if let Some(m) = target {
            let _ = self.renderer.upload_material_texture(m, slot, w, h, rgba);
        }
    }

    fn load_glb_pack(&mut self, _asset_name: &str, bytes: &[u8]) -> u32 {
        load_glb_scene(bytes).map(|s| s.nodes.len() as u32).unwrap_or(0)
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
    let dpr = js_sys::Reflect::get(&config, &"dpr".into()).ok().and_then(|v| v.as_f64()).unwrap_or(1.0).clamp(1.0, 2.0);
    let seed = js_sys::Reflect::get(&config, &"runSeed".into()).ok().and_then(|v| v.as_f64()).unwrap_or(2026.0) as u64;

    let phys_w = ((width as f64) * dpr).round().max(320.0) as u32;
    let phys_h = ((height as f64) * dpr).round().max(180.0) as u32;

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

    let info = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&info, &"backend".into(), &JsValue::from_str(backend_label));
    Ok(info.into())
}

#[wasm_bindgen]
pub fn spielcade_input(event_type: &str, code: &str, val1: f32, val2: f32) {
    ACTIVE_SANDBOX.with(|slot| {
        if let Some(app_rc) = slot.borrow().as_ref() {
            let mut app = app_rc.borrow_mut();
            match event_type {
                "keydown" => app.input.set_key_code(code, true),
                "keyup" => app.input.set_key_code(code, false),
                "pointermove" => {
                    app.input.pointer_dx += val1;
                    app.input.pointer_dy += val2;
                }
                "gamepad" => app.input.set_gamepad(val1, val2, code.contains('D'), code.contains('B')),
                _ => {}
            }
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_resize(width: u32, height: u32, dpr: f32) {
    ACTIVE_SANDBOX.with(|slot| {
        if let Some(app_rc) = slot.borrow().as_ref() {
            let mut app = app_rc.borrow_mut();
            let d = dpr.clamp(1.0, 2.0);
            let pw = ((width as f32) * d).round().max(320.0) as u32;
            let ph = ((height as f32) * d).round().max(180.0) as u32;
            app.renderer.resize(pw, ph);
            app.camera.aspect = (pw as f32) / (ph.max(1) as f32);
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_pause(paused: bool) {
    ACTIVE_SANDBOX.with(|slot| {
        if let Some(app_rc) = slot.borrow().as_ref() {
            app_rc.borrow_mut().paused = paused;
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_restart(new_seed: f64) {
    ACTIVE_SANDBOX.with(|slot| {
        if let Some(app_rc) = slot.borrow().as_ref() {
            let mut guard = app_rc.borrow_mut();
            let app = &mut *guard;
            app.world.world_seed = new_seed as u64;
            app.world.player.wanted.clear();
            app.player_rig.reset(&mut app.physics, Vec3::new(0.0, 0.30, 0.0), Quat::IDENTITY);
        }
    });
}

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
