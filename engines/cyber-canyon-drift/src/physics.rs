//! Cyber-Canyon Drift v0.4.0 — Real Deterministic 120 Hz Rapier3D Vehicle & Race Controller
//!
//! Powered by `spielcade-physics` (`PhysicsWorld` + 6-DOF 4-Wheel Raycast Pacejka `VehicleRig`)
//! with authentic suspension weight transfer, raised apex curb rumble, standing puddle hydroplane,
//! contact-manifold guardrail scraping sparks, and 24 dynamic knockable trackside bollards.

use glam::{Mat4, Quat, Vec3};
use spielcade_engine::InputState;
use spielcade_physics::{
    PhysicsWorld, VehicleConfig, VehicleRig, WheelVisualState, PHYSICS_FIXED_DT,
};

use crate::track::{CyberCanyonTrack, CHECKPOINTS_PER_LAP, ROAD_HALF_WIDTH};

pub const TOTAL_LAPS: u32 = 2;
pub const TOTAL_CHECKPOINTS: u32 = (CHECKPOINTS_PER_LAP as u32) * TOTAL_LAPS;

pub struct VehicleState {
    pub world: PhysicsWorld,
    pub rig: VehicleRig,
    pub bollard_props: Vec<usize>,

    pub pos: Vec3,
    pub rot: Quat,
    pub yaw: f32,
    pub roll: f32,
    pub steer_visual: f32,
    pub speed_ms: f32,
    pub slip_angle: f32,
    pub rpm: f32,
    pub gear: i8,
    pub lateral_g: f32,
    pub long_g: f32,
    pub is_drifting: bool,
    pub is_boosting: bool,
    pub is_braking: bool,
    pub on_curb: bool,
    pub on_puddle: bool,
    pub nitro: f32, // 0.0 .. 100.0
    pub drift_multiplier: f32,
    pub drift_chain_timer: f32,
    pub unbanked_drift_score: f32,
    pub total_score: f32,
    pub lap: u32,
    pub checkpoints_cleared: u32,
    pub next_cp_slot: usize, // 1..11 then 0 (Start/Finish)
    pub track_seg_hint: usize,
    pub track_s_meters: f32,
    pub wall_hits: u32,
    pub shake_impulse: f32,
    pub last_impact_pos: Option<Vec3>,
    pub last_impact_normal: Vec3,
    pub pad_cooldown: f32,
    pub wall_hit_cooldown: f32,
    pub run_started: bool,
    pub run_time_sec: f32,
    pub finished: bool,
    pub checkpoint_just_hit: bool,
    pub pad_just_hit: bool,
    pub road_up: Vec3,
}

impl VehicleState {
    pub fn spawn_at_start(track: &CyberCanyonTrack) -> Self {
        let mut world = PhysicsWorld::new();
        let bollard_props = track.populate_physics_world(&mut world);

        let start = track.samples[0];
        let yaw = start.forward.x.atan2(start.forward.z);
        let spawn_pos = start.pos + start.up * 0.24;
        let spawn_rot = Quat::from_rotation_y(yaw);

        let mut rig = VehicleRig::spawn(&mut world, spawn_pos, spawn_rot, VehicleConfig::default());

        // Pre-settle 4-wheel suspension smoothly for 0.25s so launch frame sits planted on tarmac
        let idle = InputState::default();
        for _ in 0..30 {
            rig.apply_forces(&mut world, &idle, false, true, PHYSICS_FIXED_DT);
            world.step_substep();
        }
        rig.snapshot_pose(&world);
        let (settled_pos, settled_rot) = rig.current_pose(&world);

        Self {
            world,
            rig,
            bollard_props,
            pos: settled_pos,
            rot: settled_rot,
            yaw,
            roll: 0.0,
            steer_visual: 0.0,
            speed_ms: 0.0,
            slip_angle: 0.0,
            rpm: 1200.0,
            gear: 1,
            lateral_g: 0.0,
            long_g: 0.0,
            is_drifting: false,
            is_boosting: false,
            is_braking: false,
            on_curb: false,
            on_puddle: false,
            nitro: 55.0,
            drift_multiplier: 1.0,
            drift_chain_timer: 0.0,
            unbanked_drift_score: 0.0,
            total_score: 0.0,
            lap: 1,
            checkpoints_cleared: 0,
            next_cp_slot: 1,
            track_seg_hint: 0,
            track_s_meters: 0.0,
            wall_hits: 0,
            shake_impulse: 0.0,
            last_impact_pos: None,
            last_impact_normal: Vec3::Y,
            pad_cooldown: 0.0,
            wall_hit_cooldown: 0.0,
            run_started: false,
            run_time_sec: 0.0,
            finished: false,
            checkpoint_just_hit: false,
            pad_just_hit: false,
            road_up: start.up,
        }
    }

    pub fn reset_to_start(&mut self, track: &CyberCanyonTrack) {
        let start = track.samples[0];
        let yaw = start.forward.x.atan2(start.forward.z);
        let spawn_pos = start.pos + start.up * 0.24;
        let spawn_rot = Quat::from_rotation_y(yaw);

        self.world.reset_dynamic_props();
        self.rig.reset(&mut self.world, spawn_pos, spawn_rot);

        let idle = InputState::default();
        for _ in 0..30 {
            self.rig
                .apply_forces(&mut self.world, &idle, false, true, PHYSICS_FIXED_DT);
            self.world.step_substep();
        }
        self.rig.snapshot_pose(&self.world);
        let (settled_pos, settled_rot) = self.rig.current_pose(&self.world);

        self.pos = settled_pos;
        self.rot = settled_rot;
        self.yaw = yaw;
        self.roll = 0.0;
        self.steer_visual = 0.0;
        self.speed_ms = 0.0;
        self.slip_angle = 0.0;
        self.rpm = 1200.0;
        self.gear = 1;
        self.lateral_g = 0.0;
        self.long_g = 0.0;
        self.is_drifting = false;
        self.is_boosting = false;
        self.is_braking = false;
        self.on_curb = false;
        self.on_puddle = false;
        self.nitro = 55.0;
        self.drift_multiplier = 1.0;
        self.drift_chain_timer = 0.0;
        self.unbanked_drift_score = 0.0;
        self.total_score = 0.0;
        self.lap = 1;
        self.checkpoints_cleared = 0;
        self.next_cp_slot = 1;
        self.track_seg_hint = 0;
        self.track_s_meters = 0.0;
        self.wall_hits = 0;
        self.shake_impulse = 0.0;
        self.last_impact_pos = None;
        self.pad_cooldown = 0.0;
        self.wall_hit_cooldown = 0.0;
        self.run_started = false;
        self.run_time_sec = 0.0;
        self.finished = false;
        self.checkpoint_just_hit = false;
        self.pad_just_hit = false;
        self.road_up = start.up;
    }

    #[inline]
    pub fn speed_kmh(&self) -> f32 {
        self.speed_ms * 3.6
    }

    #[inline]
    pub fn display_score(&self) -> u32 {
        (self.total_score + self.unbanked_drift_score)
            .round()
            .max(0.0) as u32
    }

    #[inline]
    pub fn wheels(&self) -> &[WheelVisualState; 4] {
        &self.rig.wheels
    }

    /// World model matrix for the 6-DOF Rapier3D chassis (smoothly interpolated at render `alpha`).
    #[inline]
    pub fn chassis_matrix(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.rot, self.pos)
    }

    #[inline]
    pub fn interpolated_chassis_matrix(&self, alpha: f32) -> Mat4 {
        self.rig.interpolated_chassis_matrix(&self.world, alpha)
    }

    #[inline]
    pub fn bollard_matrix(&self, idx: usize, alpha: f32) -> Mat4 {
        self.world.dynamic_prop_matrix(self.bollard_props[idx], alpha)
    }

    #[inline]
    pub fn apply_external_impulse(&mut self, impulse: Vec3) {
        self.rig.apply_impulse(&mut self.world, impulse);
    }

    #[inline]
    pub fn mass_kg(&self) -> f32 {
        self.rig.config.mass_kg
    }

    /// Advances deterministic 120 Hz Rapier3D physics (2 substeps per 60 Hz frame) + race logic.
    pub fn step(&mut self, track: &CyberCanyonTrack, input: &InputState, dt: f32) {
        self.checkpoint_just_hit = false;
        self.pad_just_hit = false;
        self.last_impact_pos = None;
        self.shake_impulse = (self.shake_impulse - dt * 4.5).max(0.0);
        self.pad_cooldown = (self.pad_cooldown - dt).max(0.0);
        self.wall_hit_cooldown = (self.wall_hit_cooldown - dt).max(0.0);

        let raw_throttle = input.throttle();
        let want_drift = input.is_down(InputState::KEY_DRIFT);
        let want_boost = input.is_down(InputState::KEY_BOOST);

        // Hold race clock & ghost rival at 00:00.0 until the pilot hits gas/drift/nitro
        if !self.run_started {
            if raw_throttle.abs() > 0.05 || want_boost || want_drift {
                self.run_started = true;
            } else {
                // Keep suspension calmly settled at idle
                self.rig.snapshot_pose(&self.world);
                self.world.snapshot_dynamic_props();
                let idle = InputState::default();
                self.rig
                    .apply_forces(&mut self.world, &idle, false, true, PHYSICS_FIXED_DT);
                self.world.step_substep();
                let (p, r) = self.rig.current_pose(&self.world);
                self.pos = p;
                self.rot = r;
                return;
            }
        }

        if !self.finished {
            self.run_time_sec += dt;
        }

        // Nitro Overdrive fuel management
        self.is_boosting =
            !self.finished && want_boost && self.nitro > 1.5 && raw_throttle >= -0.1;
        if self.is_boosting {
            self.nitro = (self.nitro - dt * 27.0).max(0.0);
        } else if !self.finished {
            self.nitro = (self.nitro + dt * 2.2).min(100.0);
        }

        // Run 2 deterministic 120 Hz Rapier3D substeps per 60 Hz simulation tick
        let coast_only = self.finished;
        for substep in 0..2 {
            if substep == 1 {
                self.rig.snapshot_pose(&self.world);
                self.world.snapshot_dynamic_props();
            }
            self.rig.apply_forces(
                &mut self.world,
                input,
                self.is_boosting,
                coast_only,
                PHYSICS_FIXED_DT,
            );
            self.world.step_substep();
        }

        let (curr_pos, curr_rot) = self.rig.current_pose(&self.world);
        self.pos = curr_pos;
        self.rot = curr_rot;

        let fwd = (curr_rot * Vec3::Z).normalize_or_zero();
        let right = (curr_rot * (-Vec3::X)).normalize_or_zero();
        self.yaw = fwd.x.atan2(fwd.z);
        self.roll = right.y.asin().clamp(-0.65, 0.65);

        let t = self.rig.telemetry;
        self.speed_ms = t.speed_ms;
        self.slip_angle = t.slip_angle;
        self.steer_visual = t.steer_visual;
        self.rpm = t.rpm;
        self.gear = t.gear;
        self.lateral_g = t.lateral_g;
        self.long_g = t.long_g;
        self.is_drifting = t.is_drifting;
        self.is_braking = t.is_braking;
        self.on_curb = t.on_curb;
        self.on_puddle = t.on_puddle;

        // Subtle tactile curb suspension vibration in camera
        if t.curb_rumble > 0.05 {
            self.shake_impulse = self.shake_impulse.max(t.curb_rumble * 0.14);
        }

        // Process exact Rapier3D contact manifold barrier & dynamic bollard impacts
        let mut hit_wall_hard = false;
        if let Some(impact) = t.last_impact {
            if impact.hit_dynamic_prop {
                // Clipped a knockable trackside safety bollard -> style bonus + subtle thump!
                if !self.finished && self.wall_hit_cooldown <= 0.0 {
                    self.total_score += 75.0;
                    self.shake_impulse = (self.shake_impulse + 0.12).min(1.0);
                    self.wall_hit_cooldown = 0.25;
                }
            } else if impact.intensity > 0.10 {
                self.last_impact_pos = Some(impact.point);
                self.last_impact_normal = impact.normal;
                self.shake_impulse = (self.shake_impulse + impact.intensity * 0.65).min(1.0);
                if impact.intensity > 0.34 && self.wall_hit_cooldown <= 0.0 && !self.finished {
                    hit_wall_hard = true;
                    self.wall_hits += 1;
                    self.wall_hit_cooldown = 0.45;
                    self.unbanked_drift_score *= 0.30;
                    self.drift_multiplier = 1.0;
                    self.drift_chain_timer = 0.0;
                }
            }
        }

        // Project onto track spline for checkpoint progression, boost pads & safety recovery
        let proj = track.project_point(self.pos, self.track_seg_hint);
        self.track_seg_hint = proj.seg_idx;
        self.track_s_meters = proj.s_meters;
        self.road_up = self.road_up.lerp(proj.up, (dt * 10.0).min(1.0)).normalize();

        // Extreme collision out-of-bounds failsafe (keeps car inside canyon even on glitch impulses)
        if proj.lateral.abs() > ROAD_HALF_WIDTH + 3.5 || self.pos.y < proj.road_pos.y - 6.0 {
            let safe_lat = proj.lateral.clamp(-(ROAD_HALF_WIDTH - 2.0), ROAD_HALF_WIDTH - 2.0);
            let safe_pos = proj.road_pos + proj.right * safe_lat + proj.up * 0.35;
            let safe_yaw = proj.forward.x.atan2(proj.forward.z);
            self.rig.clamp_if_escaped(&mut self.world, safe_pos, safe_yaw);
            self.pos = safe_pos;
            self.yaw = safe_yaw;
        }

        if self.finished {
            return;
        }

        // Drift Combo Scoring & Nitro Overdrive Generation
        let abs_slip = self.slip_angle.abs();
        if abs_slip > 0.15 && self.speed_ms > 20.0 && !hit_wall_hard {
            self.drift_chain_timer += dt;
            self.drift_multiplier = (1.0 + (self.drift_chain_timer * 0.55)).min(4.0);
            let rate = self.speed_kmh() * abs_slip * 1.48 * self.drift_multiplier;
            self.unbanked_drift_score += rate * dt;
            self.nitro = (self.nitro + dt * (11.5 + abs_slip * 14.0)).min(100.0);
        } else if self.unbanked_drift_score > 0.0 {
            self.total_score += self.unbanked_drift_score;
            self.unbanked_drift_score = 0.0;
            self.drift_multiplier = 1.0;
            self.drift_chain_timer = 0.0;
        }

        if self.speed_ms > 32.0 {
            self.total_score += (self.speed_ms - 32.0) * dt * 1.6;
        }

        // Apex Speed Boost Pads -> apply authentic 3D forward impulse directly to Rapier3D chassis!
        if self.pad_cooldown <= 0.0 {
            for pad in &track.boost_pads {
                if self.pos.distance_squared(pad.pos) < 20.0 {
                    self.pad_cooldown = 1.4;
                    self.pad_just_hit = true;
                    self.nitro = (self.nitro + 24.0).min(100.0);
                    let surge = fwd * (self.rig.config.mass_kg * 14.5);
                    self.rig.apply_impulse(&mut self.world, surge);
                    self.total_score += 350.0;
                    self.shake_impulse = (self.shake_impulse + 0.35).min(1.0);
                    break;
                }
            }
        }

        // Strictly Monotonic Checkpoint Progression (prevents reverse-farming)
        let target_seg = track.checkpoint_segments[self.next_cp_slot];
        let seg_diff = ((proj.seg_idx as isize - target_seg as isize)
            .rem_euclid(crate::track::TRACK_SEGMENTS as isize)) as usize;
        if seg_diff <= 14 {
            self.checkpoints_cleared += 1;
            self.checkpoint_just_hit = true;
            self.total_score += 450.0;
            self.nitro = (self.nitro + 8.0).min(100.0);

            if self.next_cp_slot == 0 {
                if self.checkpoints_cleared >= TOTAL_CHECKPOINTS {
                    self.total_score += self.unbanked_drift_score;
                    self.unbanked_drift_score = 0.0;
                    let par_time = 78.0_f32;
                    let time_bonus =
                        ((par_time - self.run_time_sec).max(0.0) * 420.0).min(18_000.0);
                    let clean_bonus = if self.wall_hits == 0 {
                        2500.0
                    } else {
                        (1200.0 - (self.wall_hits as f32) * 180.0).max(0.0)
                    };
                    self.total_score += 2000.0 + time_bonus + clean_bonus;
                    self.finished = true;
                } else {
                    self.lap = (self.lap + 1).min(TOTAL_LAPS);
                    self.next_cp_slot = 1;
                }
            } else {
                self.next_cp_slot = (self.next_cp_slot + 1) % CHECKPOINTS_PER_LAP;
            }
        }
    }
}
