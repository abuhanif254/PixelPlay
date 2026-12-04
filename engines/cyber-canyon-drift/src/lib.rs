//! Cyber-Canyon Drift — Spielcade 2.0 Flagship AAA 3D Original (Rust + wgpu -> WASM)
//!
//! Full-featured wet-asphalt cyber-canyon drift time-trial rendered entirely off the
//! JavaScript main thread inside an OffscreenCanvas Web Worker:
//!   - 1.8 km closed 3D wet-asphalt highway through towering basalt canyon cliffs
//!   - Procedural rain-puddle specular reflections, apex curbing & neon skyline towers
//!   - VX-09 Obsidian Viper hyper-coupe with steering/spinning wheels & twin nitro plumes
//!   - Tactile 60 Hz slip-angle drift physics, combo multiplier (1x -> 4x) & boost pads
//!   - Translucent Holographic Ghost Rival (Studio Par + Personal Best Cloud Save)
//!   - Cryptographically signed SpielcadeAbiV1 telemetry digest for verified leaderboards

pub mod car_mesh;
pub mod ghost;
pub mod physics;
pub mod track;

use std::cell::RefCell;
use std::rc::Rc;

use glam::{Mat4, Quat, Vec3};
use spielcade_engine::{
    compute_deterministic_run_digest, Camera, FramePacer, InputState, PbrRenderer,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

use crate::car_mesh::build_cyber_car_meshes;
use crate::ghost::{GhostRecorder, GhostRecording};
use crate::physics::{VehicleState, TOTAL_CHECKPOINTS, TOTAL_LAPS};
use crate::track::{CyberCanyonTrack, CHECKPOINTS_PER_LAP};

#[derive(Clone, Copy, PartialEq, Eq)]
enum CameraMode {
    Chase,
    LowDrift,
    Hood,
}

impl CameraMode {
    fn next(self) -> Self {
        match self {
            Self::Chase => Self::LowDrift,
            Self::LowDrift => Self::Hood,
            Self::Hood => Self::Chase,
        }
    }
}

struct CyberCanyonGame {
    renderer: PbrRenderer,
    camera: Camera,
    pacer: FramePacer,
    input: InputState,
    track: CyberCanyonTrack,
    car: VehicleState,
    ghost_rival: GhostRecording,
    ghost_recorder: GhostRecorder,
    personal_best_score: u32,

    slug: String,
    run_seed: u64,
    elapsed_sec: f32,
    paused: bool,
    destroyed: bool,
    run_emitted: bool,
    last_ts_ms: f64,
    last_telemetry_ms: f64,
    camera_mode: CameraMode,
    smooth_cam_eye: Vec3,
    smooth_cam_target: Vec3,

    // Dynamic scene object indices
    car_chassis_obj: usize,
    car_canopy_obj: usize,
    car_trim_obj: usize,
    car_tail_obj: usize,
    car_nitro_obj: usize,
    wheel_objs: [usize; 4],
    ghost_obj: usize,
    checkpoint_objs: [usize; CHECKPOINTS_PER_LAP],
    accent_rgb: [f32; 3],
    on_event: Option<js_sys::Function>,
}

thread_local! {
    static ACTIVE_GAME: RefCell<Option<Rc<RefCell<CyberCanyonGame>>>> = const { RefCell::new(None) };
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

impl CyberCanyonGame {
    fn build(
        mut renderer: PbrRenderer,
        slug: String,
        width: u32,
        height: u32,
        run_seed: u64,
        on_event: Option<js_sys::Function>,
    ) -> Self {
        renderer.set_fog_density(0.0048);

        let track = CyberCanyonTrack::build();

        // 1. Static environment (only 5 ultra-lean batched draw calls for the ENTIRE 1.8km canyon!)
        let road_mesh = renderer.upload_mesh(&track.build_road_mesh());
        let cliffs_mesh = renderer.upload_mesh(&track.build_canyon_walls_mesh());
        let left_rail_mesh = renderer.upload_mesh(&track.build_barrier_rail_mesh(-1.0));
        let right_rail_mesh = renderer.upload_mesh(&track.build_barrier_rail_mesh(1.0));
        let gantries_mesh = renderer.upload_mesh(&track.build_gantry_structures_mesh());

        // Wet-asphalt highway (material_type = 2.0)
        renderer.add_object(road_mesh, Mat4::IDENTITY, [0.03, 0.035, 0.05, 0.0], 0.25, 0.20, 2.0);
        // Stratified basalt canyon cliffs (material_type = 3.0)
        renderer.add_object(cliffs_mesh, Mat4::IDENTITY, [0.05, 0.055, 0.08, 0.0], 0.14, 0.65, 3.0);
        // Neon left cyan & right crimson guardrails
        renderer.add_object(left_rail_mesh, Mat4::IDENTITY, [0.0, 0.90, 1.0, 1.15], 0.35, 0.25, 0.0);
        renderer.add_object(right_rail_mesh, Mat4::IDENTITY, [1.0, 0.18, 0.34, 1.15], 0.35, 0.25, 0.0);
        // Dark titanium overhead gantries + distant canyon spires
        renderer.add_object(gantries_mesh, Mat4::IDENTITY, [0.08, 0.10, 0.14, 0.0], 0.72, 0.32, 0.0);

        // 2. Holographic Checkpoint Sector Arches (material_type = 4.0)
        let cp_mesh = renderer.upload_mesh(&CyberCanyonTrack::build_checkpoint_arch_mesh());
        let mut checkpoint_objs = [0usize; CHECKPOINTS_PER_LAP];
        for c in 0..CHECKPOINTS_PER_LAP {
            let mat = track.checkpoint_matrix(c);
            let is_next = c == 1;
            let color = if is_next {
                [0.78, 1.0, 0.0, 1.85] // Razor-lime active target gate!
            } else {
                [0.0, 0.90, 1.0, 1.15] // Electric cyan sector gate
            };
            checkpoint_objs[c] = renderer.add_object(cp_mesh, mat, color, 0.15, 0.2, 4.0);
        }

        // 3. Apex Speed Boost Pads (material_type = 4.0)
        let pad_mesh = renderer.upload_mesh(&CyberCanyonTrack::build_boost_pad_mesh());
        for i in 0..track.boost_pads.len() {
            let mat = track.boost_pad_matrix(i);
            renderer.add_object(pad_mesh, mat, [0.78, 1.0, 0.0, 1.75], 0.1, 0.15, 4.0);
        }

        // 4. Player Hyper-Coupe ("VX-09 Obsidian Viper")
        let car_meshes = build_cyber_car_meshes();
        let chassis_m = renderer.upload_mesh(&car_meshes.chassis);
        let canopy_m = renderer.upload_mesh(&car_meshes.canopy);
        let trim_m = renderer.upload_mesh(&car_meshes.neon_trim);
        let tail_m = renderer.upload_mesh(&car_meshes.tail_bar);
        let nitro_m = renderer.upload_mesh(&car_meshes.nitro_flames);
        let wheel_m = renderer.upload_mesh(&car_meshes.wheel);
        let ghost_m = renderer.upload_mesh(&car_meshes.ghost_hull);

        let car = VehicleState::spawn_at_start(&track);
        let car_xform = car.chassis_matrix();

        let car_chassis_obj = renderer.add_object(
            chassis_m,
            car_xform,
            [0.10, 0.12, 0.17, 0.0], // Matte-obsidian gunmetal clearcoat
            0.90,
            0.14,
            0.0,
        );
        let car_canopy_obj = renderer.add_object(
            canopy_m,
            car_xform,
            [0.03, 0.05, 0.09, 0.0], // Mirror-tinted cockpit glass
            0.96,
            0.05,
            0.0,
        );
        let car_trim_obj = renderer.add_object(
            trim_m,
            car_xform,
            [0.0, 0.90, 1.0, 2.2], // Electric cyan DRL & skirt glow
            0.2,
            0.15,
            0.0,
        );
        let car_tail_obj = renderer.add_object(
            tail_m,
            car_xform,
            [1.0, 0.12, 0.25, 2.1], // Crimson full-width tail lightbar
            0.1,
            0.2,
            0.0,
        );
        let car_nitro_obj = renderer.add_object(
            nitro_m,
            car_xform,
            [0.0, 0.95, 1.0, 2.8], // Twin plasma exhaust flames
            0.0,
            0.1,
            4.0,
        );
        renderer.set_object_visible(car_nitro_obj, false);

        let mut wheel_objs = [0usize; 4];
        for w in &mut wheel_objs {
            *w = renderer.add_object(wheel_m, car_xform, [0.05, 0.055, 0.07, 0.0], 0.45, 0.42, 0.0);
        }

        // 5. Holographic Ghost Rival Car (material_type = 5.0)
        let ghost_rival = GhostRecording::build_studio_par_ghost(&track);
        let ghost_obj = renderer.add_object(
            ghost_m,
            car_xform,
            [0.0, 0.95, 1.0, 1.6],
            0.2,
            0.1,
            5.0,
        );

        let mut camera = Camera::new(width as f32 / height.max(1) as f32);
        camera.fov_y_rad = 56.0_f32.to_radians();
        camera.far = 480.0;

        let fwd3 = Vec3::new(car.yaw.sin(), 0.0, car.yaw.cos());
        let init_eye = car.pos - fwd3 * 7.8 + Vec3::Y * 2.85;
        let init_target = car.pos + fwd3 * 6.0 + Vec3::Y * 1.1;
        camera.set_look_at(init_eye, init_target, Vec3::Y);

        let now = now_ms();

        Self {
            renderer,
            camera,
            pacer: FramePacer::new(60),
            input: InputState::default(),
            track,
            car,
            ghost_rival,
            ghost_recorder: GhostRecorder::new(),
            personal_best_score: 0,
            slug,
            run_seed,
            elapsed_sec: 0.0,
            paused: false,
            destroyed: false,
            run_emitted: false,
            last_ts_ms: now,
            last_telemetry_ms: now,
            camera_mode: CameraMode::Chase,
            smooth_cam_eye: init_eye,
            smooth_cam_target: init_target,
            car_chassis_obj,
            car_canopy_obj,
            car_trim_obj,
            car_tail_obj,
            car_nitro_obj,
            wheel_objs,
            ghost_obj,
            checkpoint_objs,
            accent_rgb: [0.0, 0.90, 1.0],
            on_event,
        }
    }

    fn update_checkpoint_highlights(&mut self) {
        let next_slot = self.car.next_cp_slot;
        for c in 0..CHECKPOINTS_PER_LAP {
            let color = if c == next_slot {
                [0.78, 1.0, 0.0, 2.1] // Razor-lime next target arch
            } else if c == 0 {
                [1.0, 0.22, 0.38, 1.45] // Crimson-rose Start/Finish arch
            } else {
                [0.0, 0.88, 1.0, 0.95] // Electric cyan ambient sector arch
            };
            self.renderer
                .update_object_appearance(self.checkpoint_objs[c], color, 0.15, 0.2, 4.0);
        }
    }

    fn tick(&mut self, dt: f32) {
        self.elapsed_sec += dt;
        self.car.step(&self.track, &self.input, dt);

        if !self.car.finished {
            self.ghost_recorder.maybe_record(
                self.car.run_time_sec,
                self.car.pos,
                self.car.yaw,
                self.car.roll,
            );
        }

        if self.car.checkpoint_just_hit {
            self.update_checkpoint_highlights();
        }

        // Update player vehicle transforms & wheel animation
        let car_xform = self.car.chassis_matrix();
        self.renderer.update_object_transform(self.car_chassis_obj, car_xform);
        self.renderer.update_object_transform(self.car_canopy_obj, car_xform);
        self.renderer.update_object_transform(self.car_trim_obj, car_xform);
        self.renderer.update_object_transform(self.car_tail_obj, car_xform);

        // Dynamic tail lightbar & plasma exhaust glow
        let tail_color = if self.car.is_boosting {
            [0.0, 0.96, 1.0, 3.2]
        } else if self.car.is_braking {
            [1.0, 0.08, 0.16, 3.5]
        } else if self.car.is_drifting {
            [1.0, 0.42, 0.12, 2.8]
        } else {
            [1.0, 0.14, 0.28, 1.9]
        };
        self.renderer
            .update_object_appearance(self.car_tail_obj, tail_color, 0.1, 0.2, 0.0);

        let show_flames = self.car.is_boosting || (self.car.is_drifting && self.car.speed_ms > 32.0);
        self.renderer.set_object_visible(self.car_nitro_obj, show_flames);
        if show_flames {
            let pulse = 0.85 + 0.35 * (self.elapsed_sec * 38.0).sin();
            let scale_z = if self.car.is_boosting { 1.45 * pulse } else { 0.72 * pulse };
            let flame_xform = car_xform * Mat4::from_scale(Vec3::new(1.0, 1.0, scale_z));
            self.renderer.update_object_transform(self.car_nitro_obj, flame_xform);
            let flame_col = if self.car.is_boosting {
                [0.25, 0.96, 1.0, 3.4]
            } else {
                [1.0, 0.45, 0.10, 2.5]
            };
            self.renderer
                .update_object_appearance(self.car_nitro_obj, flame_col, 0.0, 0.1, 4.0);
        }

        // 4 independent wheels: front steer (-steer_visual in RH coords), all spin
        let wheel_offsets: [(Vec3, bool); 4] = [
            (Vec3::new(-0.98, 0.38, 1.38), true),
            (Vec3::new(0.98, 0.38, 1.38), true),
            (Vec3::new(-1.02, 0.38, -1.36), false),
            (Vec3::new(1.02, 0.38, -1.36), false),
        ];
        for (i, &(offset, is_front)) in wheel_offsets.iter().enumerate() {
            let steer_rot = if is_front {
                Quat::from_rotation_y(-self.car.steer_visual * 0.44 + self.car.slip_angle * 0.28)
            } else {
                Quat::IDENTITY
            };
            let spin_rot = Quat::from_rotation_x(self.car.wheel_spin);
            let local_m = Mat4::from_rotation_translation(steer_rot * spin_rot, offset);
            self.renderer
                .update_object_transform(self.wheel_objs[i], car_xform * local_m);
        }

        // Update Holographic Ghost Rival Car
        if let Some(ghost_mat) = self.ghost_rival.sample_matrix(self.car.run_time_sec) {
            self.renderer.set_object_visible(self.ghost_obj, true);
            self.renderer.update_object_transform(self.ghost_obj, ghost_mat);
        } else {
            self.renderer.set_object_visible(self.ghost_obj, false);
        }

        // Spring-Damped Speed-Reactive Chase / Low / Hood Camera
        let fwd_h = Vec3::new(self.car.yaw.sin(), 0.0, self.car.yaw.cos());
        let right_h = Vec3::new(-self.car.yaw.cos(), 0.0, self.car.yaw.sin());
        let speed_ratio = (self.car.speed_ms / 95.0).clamp(0.0, 1.0);

        let (desired_eye, desired_target, desired_fov_deg) = match self.camera_mode {
            CameraMode::Chase => {
                let back = 7.4 + speed_ratio * 1.45;
                let height = 2.65 + speed_ratio * 0.35;
                let drift_swing = right_h * (self.car.slip_angle * 2.1);
                (
                    self.car.pos - fwd_h * back + Vec3::Y * height + drift_swing,
                    self.car.pos + fwd_h * 9.5 + Vec3::Y * 1.2,
                    55.0 + speed_ratio * 14.0 + if self.car.is_boosting { 6.0 } else { 0.0 },
                )
            }
            CameraMode::LowDrift => {
                let back = 5.6 + speed_ratio * 0.9;
                let drift_swing = right_h * (self.car.slip_angle * 2.6);
                (
                    self.car.pos - fwd_h * back + Vec3::Y * 1.55 + drift_swing,
                    self.car.pos + fwd_h * 11.0 + Vec3::Y * 0.9,
                    60.0 + speed_ratio * 15.0 + if self.car.is_boosting { 7.0 } else { 0.0 },
                )
            }
            CameraMode::Hood => (
                self.car.pos + fwd_h * 0.9 + Vec3::Y * 1.25,
                self.car.pos + fwd_h * 22.0 + Vec3::Y * 0.85,
                64.0 + speed_ratio * 12.0,
            ),
        };

        let follow_lerp = match self.camera_mode {
            CameraMode::Hood => 1.0,
            _ => (dt * 9.5).min(1.0),
        };
        self.smooth_cam_eye = self.smooth_cam_eye.lerp(desired_eye, follow_lerp);
        self.smooth_cam_target = self.smooth_cam_target.lerp(desired_target, (dt * 12.0).min(1.0));

        // Subtle high-speed / boost / wall-scrape micro-shake
        let shake_amp = self.car.shake_impulse * 0.22
            + if self.car.is_boosting { 0.035 } else { 0.0 };
        let shake = if shake_amp > 0.001 {
            Vec3::new(
                (self.elapsed_sec * 57.0).sin() * shake_amp,
                (self.elapsed_sec * 73.0).cos() * shake_amp * 0.65,
                0.0,
            )
        } else {
            Vec3::ZERO
        };

        let target_fov = desired_fov_deg.to_radians();
        self.camera.fov_y_rad += (target_fov - self.camera.fov_y_rad) * (dt * 6.5).min(1.0);
        let cam_bank = Quat::from_axis_angle(fwd_h, self.car.roll * 0.32) * Vec3::Y;
        self.camera
            .set_look_at(self.smooth_cam_eye + shake, self.smooth_cam_target, cam_bank);

        // Emit verified completion once on Lap 2 finish!
        if self.car.finished && !self.run_emitted {
            self.run_emitted = true;
            self.complete_run();
        }
    }

    fn frame(&mut self, ts_ms: f64) {
        if self.destroyed {
            return;
        }
        let raw_dt = ((ts_ms - self.last_ts_ms) / 1000.0) as f32;
        self.last_ts_ms = ts_ms;

        if !self.paused {
            let steps = self.pacer.advance(raw_dt.max(0.001));
            for _ in 0..steps {
                let dt = self.pacer.fixed_dt;
                self.tick(dt);
            }
        }

        // Dynamic Headlight Pool ahead of nose + Tail/Drift/Nitro Glow behind diffuser
        let fwd_h = Vec3::new(self.car.yaw.sin(), 0.0, self.car.yaw.cos());
        let headlight_pos = self.car.pos + fwd_h * 9.5 + Vec3::Y * 1.6;
        let tail_pos = self.car.pos - fwd_h * 3.4 + Vec3::Y * 0.9;
        let (tail_rgb, tail_power) = if self.car.is_boosting {
            ([0.1, 0.95, 1.0], 42.0)
        } else if self.car.is_drifting {
            ([1.0, 0.35, 0.12], 32.0)
        } else {
            ([1.0, 0.14, 0.28], 18.0)
        };

        self.renderer.render_with_lights(
            &self.camera,
            self.elapsed_sec,
            self.accent_rgb,
            (headlight_pos, 58.0),
            (tail_pos, tail_rgb, tail_power),
            if self.car.is_boosting { 1.0 } else { 0.0 },
        );

        // Emit throttled telemetry (~10 Hz) to React HUD, WebAudio Synth & Live Competitive Rail
        if ts_ms - self.last_telemetry_ms >= 100.0 {
            self.last_telemetry_ms = ts_ms;
            let obj = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&obj, &"fps".into(), &JsValue::from(self.pacer.rolling_fps()));
            let _ = js_sys::Reflect::set(
                &obj,
                &"frameTimeMs".into(),
                &JsValue::from((self.pacer.rolling_frame_ms() * 10.0).round() / 10.0),
            );
            let _ = js_sys::Reflect::set(&obj, &"score".into(), &JsValue::from(self.car.display_score()));
            let _ = js_sys::Reflect::set(&obj, &"speedKmh".into(), &JsValue::from(self.car.speed_kmh().round() as u32));
            let _ = js_sys::Reflect::set(
                &obj,
                &"driftMultiplier".into(),
                &JsValue::from((self.car.drift_multiplier * 10.0).round() / 10.0),
            );
            let _ = js_sys::Reflect::set(&obj, &"lap".into(), &JsValue::from(self.car.lap));
            let _ = js_sys::Reflect::set(&obj, &"totalLaps".into(), &JsValue::from(TOTAL_LAPS));
            let _ = js_sys::Reflect::set(&obj, &"checkpoints".into(), &JsValue::from(self.car.checkpoints_cleared));
            let _ = js_sys::Reflect::set(&obj, &"totalCheckpoints".into(), &JsValue::from(TOTAL_CHECKPOINTS));
            let _ = js_sys::Reflect::set(&obj, &"nitroPct".into(), &JsValue::from(self.car.nitro.round() as u32));
            let _ = js_sys::Reflect::set(
                &obj,
                &"driftScore".into(),
                &JsValue::from(self.car.unbanked_drift_score.round() as u32),
            );
            let _ = js_sys::Reflect::set(&obj, &"isDrifting".into(), &JsValue::from(self.car.is_drifting));
            let _ = js_sys::Reflect::set(&obj, &"isBoosting".into(), &JsValue::from(self.car.is_boosting));
            let _ = js_sys::Reflect::set(
                &obj,
                &"lapTimeMs".into(),
                &JsValue::from((self.car.run_time_sec * 1000.0).round() as u32),
            );
            let _ = js_sys::Reflect::set(
                &obj,
                &"backend".into(),
                &JsValue::from_str(self.renderer.backend_label),
            );
            let state_str = if self.car.finished {
                "finished"
            } else if self.paused {
                "paused"
            } else {
                "playing"
            };
            let _ = js_sys::Reflect::set(&obj, &"state".into(), &JsValue::from_str(state_str));
            emit_event(&self.on_event, "TELEMETRY", obj.into());
        }
    }

    fn complete_run(&mut self) {
        let final_score = self.car.display_score() as u64;
        let duration_ms = ((self.car.run_time_sec * 1000.0).round() as u64).max(3000);
        let cp = self.car.checkpoints_cleared as u64;
        let digest = compute_deterministic_run_digest(
            &self.slug,
            self.run_seed,
            final_score,
            duration_ms,
            cp,
        );

        // Save Personal Best Ghost locally & to Supabase Cloud Saves!
        if (final_score as u32) >= self.personal_best_score {
            self.personal_best_score = final_score as u32;
            let new_ghost = self.ghost_recorder.finish(final_score as u32, self.car.run_time_sec);
            let serialized = new_ghost.serialize_compact();
            self.ghost_rival = new_ghost;

            let save_obj = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&save_obj, &"slotKey".into(), &JsValue::from_str("pb_ghost_v1"));
            let _ = js_sys::Reflect::set(&save_obj, &"payload".into(), &JsValue::from_str(&serialized));
            emit_event(&self.on_event, "SAVE_REQUEST", save_obj.into());
        }

        let obj = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&obj, &"score".into(), &JsValue::from(final_score as u32));
        let _ = js_sys::Reflect::set(&obj, &"durationMs".into(), &JsValue::from(duration_ms as u32));
        let _ = js_sys::Reflect::set(&obj, &"checkpoints".into(), &JsValue::from(cp as u32));
        let _ = js_sys::Reflect::set(&obj, &"telemetryHash".into(), &JsValue::from_str(&digest));
        emit_event(&self.on_event, "RUN_COMPLETE", obj.into());
    }

    fn restart(&mut self, new_seed: u64) {
        self.run_seed = new_seed;
        self.car = VehicleState::spawn_at_start(&self.track);
        self.ghost_recorder.reset();
        self.run_emitted = false;
        self.paused = false;
        self.last_ts_ms = now_ms();
        self.update_checkpoint_highlights();

        let fwd_h = Vec3::new(self.car.yaw.sin(), 0.0, self.car.yaw.cos());
        self.smooth_cam_eye = self.car.pos - fwd_h * 7.8 + Vec3::Y * 2.85;
        self.smooth_cam_target = self.car.pos + fwd_h * 6.0 + Vec3::Y * 1.1;
    }
}

#[wasm_bindgen]
pub async fn spielcade_init(
    canvas: JsValue,
    config: JsValue,
    on_event: Option<js_sys::Function>,
) -> Result<JsValue, JsValue> {
    let width = js_sys::Reflect::get(&config, &"width".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(1280.0) as u32;
    let height = js_sys::Reflect::get(&config, &"height".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(720.0) as u32;
    let dpr = js_sys::Reflect::get(&config, &"dpr".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0)
        .clamp(1.0, 2.0) as f32;
    let run_seed = js_sys::Reflect::get(&config, &"runSeed".into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0) as u64;
    let slug = js_sys::Reflect::get(&config, &"slug".into())
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_else(|| "cyber-canyon-drift".to_string());

    let pixel_w = ((width as f32) * dpr).round().max(1.0) as u32;
    let pixel_h = ((height as f32) * dpr).round().max(1.0) as u32;

    let renderer = if let Ok(offscreen) = canvas.clone().dyn_into::<web_sys::OffscreenCanvas>() {
        PbrRenderer::from_offscreen_canvas(offscreen, pixel_w, pixel_h)
            .await
            .map_err(|e| JsValue::from_str(&e))?
    } else if let Ok(html_canvas) = canvas.dyn_into::<web_sys::HtmlCanvasElement>() {
        PbrRenderer::from_html_canvas(html_canvas, pixel_w, pixel_h)
            .await
            .map_err(|e| JsValue::from_str(&e))?
    } else {
        return Err(JsValue::from_str("Expected OffscreenCanvas or HtmlCanvasElement"));
    };

    let backend_str = renderer.backend_label;
    let game = Rc::new(RefCell::new(CyberCanyonGame::build(
        renderer, slug, pixel_w, pixel_h, run_seed, on_event,
    )));

    ACTIVE_GAME.with(|slot| {
        *slot.borrow_mut() = Some(game.clone());
    });

    let raf_handle: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let raf_clone = raf_handle.clone();
    let game_loop = game.clone();

    *raf_clone.borrow_mut() = Some(Closure::wrap(Box::new(move |ts: f64| {
        let still_alive = {
            let mut g = game_loop.borrow_mut();
            g.frame(ts);
            !g.destroyed
        };
        if still_alive {
            if let Some(ref cb) = *raf_handle.borrow() {
                schedule_raf(cb);
            }
        }
    }) as Box<dyn FnMut(f64)>));

    if let Some(ref cb) = *raf_clone.borrow() {
        schedule_raf(cb);
    }

    Ok(JsValue::from_str(backend_str))
}

#[wasm_bindgen]
pub fn spielcade_resize(width: u32, height: u32, dpr: f32) {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow().as_ref() {
            let mut g = game.borrow_mut();
            let scale = dpr.clamp(1.0, 2.0) * g.pacer.render_scale;
            let pw = ((width as f32) * scale).round().max(1.0) as u32;
            let ph = ((height as f32) * scale).round().max(1.0) as u32;
            g.camera.aspect = (pw as f32) / (ph.max(1) as f32);
            g.renderer.resize(pw, ph);
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_input_key(code: &str, pressed: bool) {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow().as_ref() {
            let mut g = game.borrow_mut();
            g.input.set_key_code(code, pressed);
            if pressed && code == "KeyC" {
                g.camera_mode = g.camera_mode.next();
            }
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_input_pointer(dx: f32, dy: f32, _buttons: u32) {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow().as_ref() {
            let mut g = game.borrow_mut();
            g.input.pointer_dx += dx;
            g.input.pointer_dy += dy;
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_input_gamepad(axes: &[f32], buttons: &[f32]) {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow().as_ref() {
            let mut g = game.borrow_mut();
            let raw_steer = axes.first().copied().unwrap_or(0.0);
            let steer = if raw_steer.abs() < 0.12 { 0.0 } else { raw_steer };
            let rt = buttons.get(7).copied().unwrap_or(0.0);
            let lt = buttons.get(6).copied().unwrap_or(0.0);
            let drift = buttons.first().copied().unwrap_or(0.0) > 0.5
                || buttons.get(2).copied().unwrap_or(0.0) > 0.5;
            let boost = buttons.get(1).copied().unwrap_or(0.0) > 0.5
                || buttons.get(5).copied().unwrap_or(0.0) > 0.5;
            g.input.set_gamepad(steer, rt - lt, drift, boost);
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_load_save(_slot_key: &str, payload: &str) {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow().as_ref() {
            let mut g = game.borrow_mut();
            if let Some(parsed) = GhostRecording::parse_compact(payload) {
                g.personal_best_score = parsed.score;
                g.ghost_rival = parsed;
            }
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_pause() {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow().as_ref() {
            game.borrow_mut().paused = true;
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_resume() {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow().as_ref() {
            let mut g = game.borrow_mut();
            g.paused = false;
            g.last_ts_ms = now_ms();
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_restart(new_seed: u32) {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow().as_ref() {
            game.borrow_mut().restart(new_seed as u64);
        }
    });
}

#[wasm_bindgen]
pub fn spielcade_set_audio(_muted: bool, _volume: f32) {}

#[wasm_bindgen]
pub fn spielcade_destroy() {
    ACTIVE_GAME.with(|slot| {
        if let Some(game) = slot.borrow_mut().take() {
            game.borrow_mut().destroyed = true;
        }
    });
}
