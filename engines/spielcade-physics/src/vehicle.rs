//! True 6-DOF Simcade VehicleRig built on Deterministic Rapier3D:
//!   - 4 independent raycast spring-damper wheel assemblies (asymmetric bump/rebound + bump-stops)
//!   - Front & rear Anti-Roll Bars (ARB) transferring lateral load realistically
//!   - Simplified Pacejka Magic Formula tire forces driven by live vertical load (authentic weight transfer!)
//!   - Simcade Drift Stability & Counter-Steer Assist (keyboard, gamepad & touch accessible)
//!   - 6-Speed automatic drivetrain with torque curve, RPM rev limiter & Nitro Overdrive

use glam::{Mat4, Quat, Vec3};
use rapier3d::prelude::*;
use spielcade_abi::InputState;

use crate::surface::SurfaceMaterial;
use crate::world::{
    from_rapier_iso, to_rapier_iso, ImpactEvent, PhysicsWorld, GROUP_CHARACTER,
    GROUP_DYNAMIC_PROP, GROUP_STATIC_WORLD, GROUP_VEHICLE,
};

#[derive(Clone, Debug)]
pub struct VehicleConfig {
    pub mass_kg: f32,
    pub wheel_radius: f32,
    pub suspension_rest_len: f32,
    pub suspension_max_travel: f32,
    pub front_spring_k: f32,
    pub rear_spring_k: f32,
    pub bump_damping: f32,
    pub rebound_damping: f32,
    pub front_arb_k: f32,
    pub rear_arb_k: f32,
    pub wheel_mounts: [Vec3; 4], // FL (+X,+Z), FR (-X,+Z), RL (+X,-Z), RR (-X,-Z)
    pub max_steer_rad: f32,
    pub peak_drive_force: f32,
    pub peak_brake_force: f32,
    pub max_speed_ms: f32,
    pub nitro_max_speed_ms: f32,
    pub downforce_coeff: f32,
    pub drag_coeff: f32,
    pub pacejka_b: f32,
    pub pacejka_c: f32,
    pub pacejka_d: f32,
    pub pacejka_e: f32,
}

impl Default for VehicleConfig {
    fn default() -> Self {
        // Tuned for Grand-Touring Supercar (1,340 kg mid-engine chassis — planted, expressive pitch/roll!)
        Self {
            mass_kg: 1340.0,
            wheel_radius: 0.39,
            suspension_rest_len: 0.35,
            suspension_max_travel: 0.29,
            front_spring_k: 24_200.0,
            rear_spring_k: 22_800.0,
            bump_damping: 3_050.0,
            rebound_damping: 4_400.0,
            front_arb_k: 10_500.0,
            rear_arb_k: 8_600.0,
            wheel_mounts: [
                Vec3::new(0.95, 0.60, 1.38),   // 0: Front-Left  (+X, +Z)
                Vec3::new(-0.95, 0.60, 1.38),  // 1: Front-Right (-X, +Z)
                Vec3::new(0.98, 0.60, -1.36),  // 2: Rear-Left   (+X, -Z)
                Vec3::new(-0.98, 0.60, -1.36), // 3: Rear-Right  (-X, -Z)
            ],
            max_steer_rad: 0.44,
            peak_drive_force: 22_800.0,
            peak_brake_force: 29_000.0,
            max_speed_ms: 78.0,       // ~281 km/h natural top speed
            nitro_max_speed_ms: 98.0, // ~353 km/h Nitro Overdrive
            downforce_coeff: 2.05,
            drag_coeff: 0.40,
            pacejka_b: 8.2,
            pacejka_c: 1.42,
            pacejka_d: 1.62,
            pacejka_e: 0.48,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct WheelVisualState {
    pub local_offset: Vec3,
    pub steer_rad: f32,
    pub spin_rad: f32,
    pub compression: f32,
    pub compression_ratio: f32,
    pub normal_load_n: f32,
    pub slip_angle: f32,
    pub slip_ratio: f32,
    pub grounded: bool,
    pub contact_point: Vec3,
    pub contact_normal: Vec3,
    pub surface: SurfaceMaterial,
}

impl Default for WheelVisualState {
    fn default() -> Self {
        Self {
            local_offset: Vec3::ZERO,
            steer_rad: 0.0,
            spin_rad: 0.0,
            compression: 0.0,
            compression_ratio: 0.0,
            normal_load_n: 0.0,
            slip_angle: 0.0,
            slip_ratio: 0.0,
            grounded: false,
            contact_point: Vec3::ZERO,
            contact_normal: Vec3::Y,
            surface: SurfaceMaterial::WetAsphalt,
        }
    }
}

#[derive(Copy, Clone, Debug, Default)]
pub struct VehicleTelemetry {
    pub speed_ms: f32,
    pub speed_kmh: f32,
    pub forward_speed_ms: f32,
    pub slip_angle: f32,
    pub rpm: f32,
    pub gear: i8, // -1 = R, 1..=6 = Forward
    pub lateral_g: f32,
    pub long_g: f32,
    pub steer_visual: f32,
    pub is_drifting: bool,
    pub is_boosting: bool,
    pub is_braking: bool,
    pub grounded_wheels: u8,
    pub on_curb: bool,
    pub on_puddle: bool,
    pub curb_rumble: f32,
    pub last_impact: Option<ImpactEvent>,
}

pub struct VehicleRig {
    pub config: VehicleConfig,
    pub body: RigidBodyHandle,
    pub collider: ColliderHandle,
    pub wheels: [WheelVisualState; 4],
    pub telemetry: VehicleTelemetry,

    prev_pos: Vec3,
    prev_rot: Quat,
    prev_compressions: [f32; 4],
    prev_vel: Vec3,
    steer_filtered: f32,
    throttle_filtered: f32,
    brake_filtered: f32,
    shift_cooldown: f32,
    curb_phase: f32,
}

const GEAR_RATIOS: [f32; 7] = [3.42, 2.48, 1.88, 1.46, 1.16, 0.94, 0.76];
const FINAL_DRIVE: f32 = 3.55;

impl VehicleRig {
    pub fn spawn(world: &mut PhysicsWorld, pos: Vec3, rot: Quat, config: VehicleConfig) -> Self {
        let iso = to_rapier_iso(pos, rot);
        let rb = RigidBodyBuilder::dynamic()
            .position(iso)
            .linear_damping(0.06)
            .angular_damping(0.42)
            .ccd_enabled(true)
            .can_sleep(false)
            .build();
        let body = world.bodies.insert(rb);

        // Elevated smooth cuboid hull collider: stays clear of road/curbs while grazing guardrails smoothly
        let hull = ColliderBuilder::cuboid(0.95, 0.34, 2.28)
            .translation(vector![0.0, 0.64, 0.02])
            .mass(config.mass_kg)
            .friction(0.06)
            .restitution(0.14)
            .collision_groups(InteractionGroups::new(
                GROUP_VEHICLE,
                GROUP_STATIC_WORLD | GROUP_DYNAMIC_PROP | GROUP_CHARACTER,
            ))
            .build();
        let collider = world.colliders.insert_with_parent(hull, body, &mut world.bodies);

        let mut wheels = [WheelVisualState::default(); 4];
        for i in 0..4 {
            let m = config.wheel_mounts[i];
            wheels[i].local_offset = Vec3::new(m.x, m.y - config.suspension_rest_len * 0.62, m.z);
        }

        Self {
            config,
            body,
            collider,
            wheels,
            telemetry: VehicleTelemetry {
                rpm: 1200.0,
                gear: 1,
                ..Default::default()
            },
            prev_pos: pos,
            prev_rot: rot,
            prev_compressions: [0.12; 4],
            prev_vel: Vec3::ZERO,
            steer_filtered: 0.0,
            throttle_filtered: 0.0,
            brake_filtered: 0.0,
            shift_cooldown: 0.0,
            curb_phase: 0.0,
        }
    }

    pub fn reset(&mut self, world: &mut PhysicsWorld, pos: Vec3, rot: Quat) {
        self.prev_pos = pos;
        self.prev_rot = rot;
        self.prev_compressions = [0.12; 4];
        self.prev_vel = Vec3::ZERO;
        self.steer_filtered = 0.0;
        self.throttle_filtered = 0.0;
        self.brake_filtered = 0.0;
        self.shift_cooldown = 0.0;
        self.telemetry = VehicleTelemetry {
            rpm: 1200.0,
            gear: 1,
            ..Default::default()
        };
        for i in 0..4 {
            let m = self.config.wheel_mounts[i];
            self.wheels[i] = WheelVisualState {
                local_offset: Vec3::new(m.x, m.y - self.config.suspension_rest_len * 0.62, m.z),
                ..Default::default()
            };
        }
        if let Some(rb) = world.bodies.get_mut(self.body) {
            rb.set_position(to_rapier_iso(pos, rot), true);
            rb.set_linvel(vector![0.0, 0.0, 0.0], true);
            rb.set_angvel(vector![0.0, 0.0, 0.0], true);
            rb.reset_forces(true);
            rb.reset_torques(true);
        }
    }

    /// Snapshots chassis pose before a physics substep so rendering interpolates smoothly.
    pub fn snapshot_pose(&mut self, world: &PhysicsWorld) {
        if let Some(rb) = world.bodies.get(self.body) {
            let (pos, rot) = from_rapier_iso(rb.position());
            self.prev_pos = pos;
            self.prev_rot = rot;
        }
    }

    pub fn current_pose(&self, world: &PhysicsWorld) -> (Vec3, Quat) {
        if let Some(rb) = world.bodies.get(self.body) {
            from_rapier_iso(rb.position())
        } else {
            (self.prev_pos, self.prev_rot)
        }
    }

    pub fn interpolated_pose(&self, world: &PhysicsWorld, alpha: f32) -> (Vec3, Quat) {
        let (curr_pos, curr_rot) = self.current_pose(world);
        (
            self.prev_pos.lerp(curr_pos, alpha),
            self.prev_rot.slerp(curr_rot, alpha),
        )
    }

    pub fn interpolated_chassis_matrix(&self, world: &PhysicsWorld, alpha: f32) -> Mat4 {
        let (pos, rot) = self.interpolated_pose(world, alpha);
        Mat4::from_rotation_translation(rot, pos)
    }

    /// Steps 4-wheel raycast suspension, anti-roll bars, Pacejka simcade tires,
    /// aerodynamic downforce, and 6-speed drivetrain for one `dt` (`1/120 s`) substep.
    pub fn apply_forces(
        &mut self,
        world: &mut PhysicsWorld,
        input: &InputState,
        boosting: bool,
        coast_only: bool,
        dt: f32,
    ) {
        let (pos, rot, linvel, angvel) = {
            let Some(rb) = world.bodies.get(self.body) else {
                return;
            };
            let (p, r) = from_rapier_iso(rb.position());
            let lv = rb.linvel();
            let av = rb.angvel();
            (p, r, Vec3::new(lv.x, lv.y, lv.z), Vec3::new(av.x, av.y, av.z))
        };

        let chassis_fwd = (rot * Vec3::Z).normalize_or_zero();
        let chassis_up = (rot * Vec3::Y).normalize_or_zero();
        // Right-handed +Z forward, +Y up => screen-right = forward x up = -X local!
        let chassis_right = (rot * (-Vec3::X)).normalize_or_zero();

        let v_fwd = linvel.dot(chassis_fwd);
        let v_right = linvel.dot(chassis_right);
        let speed = linvel.length();

        let raw_steer = if coast_only { 0.0 } else { input.steer() };
        let raw_throttle = if coast_only { 0.0 } else { input.throttle() };
        let want_drift = !coast_only && input.is_down(InputState::KEY_DRIFT);

        // Smooth realistic analog pedal ramps with instant brake-override safety (just like real ECU drive-by-wire!)
        let brake_target = (-raw_throttle).max(0.0);
        let gas_target = if brake_target > 0.05 { 0.0 } else { raw_throttle.max(0.0) };
        let gas_rate = if gas_target > self.throttle_filtered { 10.0 } else { 18.0 };
        let brk_rate = if brake_target > self.brake_filtered { 18.0 } else { 15.0 };
        if brake_target > 0.05 {
            self.throttle_filtered = 0.0;
        } else {
            self.throttle_filtered += (gas_target - self.throttle_filtered) * (dt * gas_rate).min(1.0);
        }
        self.brake_filtered += (brake_target - self.brake_filtered) * (dt * brk_rate).min(1.0);

        // Realistic Speed-Sensitive Steering Rack:
        //   - Agile 25 deg lock for tight hairpins & low-speed cruising
        //   - Poised ~4.8 deg progressive lock at 220+ km/h (zero twitchy highway snapping!)
        //   - Natural caster self-centering return rate
        let speed_steer_scale = (1.0 / (1.0 + (speed * 0.032).powf(1.85))).clamp(0.20, 1.0);
        let shaped_steer = raw_steer.signum() * raw_steer.abs().powf(1.15);
        let target_steer = shaped_steer * speed_steer_scale;
        let steer_rate = if raw_steer.abs() > 0.05 { 7.2 } else { 11.8 };
        self.steer_filtered += (target_steer - self.steer_filtered) * (dt * steer_rate).min(1.0);

        let slip_angle = v_right.atan2(v_fwd.abs().max(2.0)).clamp(-1.05, 1.05);
        let natural_oversteer = speed > 22.0 && slip_angle.abs() > 0.16 && self.throttle_filtered > 0.15;
        let drifting_now = !coast_only
            && ((want_drift && speed > 15.0 && (raw_steer.abs() > 0.05 || slip_angle.abs() > 0.10))
                || natural_oversteer
                || (self.telemetry.is_drifting
                    && speed > 14.0
                    && slip_angle.abs() > 0.12
                    && brake_target < 0.35));

        // --------------------------------------------------------------------
        // 1. Cast 4 Independent Suspension Rays & Measure Compressions
        // --------------------------------------------------------------------
        let ray_len = self.config.suspension_rest_len + self.config.wheel_radius;
        let ray_dir = -chassis_up;

        let mut compressions = [0.0_f32; 4];
        let mut hits: [Option<crate::world::RaycastHit>; 4] = [None; 4];
        let mut grounded_count = 0u8;
        let mut any_curb = false;
        let mut any_puddle = false;

        self.curb_phase += speed * dt;

        for i in 0..4 {
            let mount_local = self.config.wheel_mounts[i];
            let mount_world = pos + rot * mount_local;
            if let Some(hit) = world.cast_static_ray(mount_world, ray_dir, ray_len, self.body) {
                let surf = hit.surface;
                let props = surf.properties();
                if surf == SurfaceMaterial::ApexCurb {
                    any_curb = true;
                } else if surf == SurfaceMaterial::StandingPuddle {
                    any_puddle = true;
                }

                // Authentic tactile apex curb vertical rumble ripple into suspension travel!
                let curb_bump = if props.bump_amplitude > 0.0 && speed > 3.0 {
                    (self.curb_phase * props.bump_frequency + (i as f32) * 1.1).sin()
                        * props.bump_amplitude
                } else {
                    0.0
                };

                let raw_comp = (ray_len - hit.toi + curb_bump).clamp(0.0, self.config.suspension_max_travel);
                compressions[i] = raw_comp;
                hits[i] = Some(hit);
                grounded_count += 1;
            } else {
                compressions[i] = 0.0;
            }
        }

        // --------------------------------------------------------------------
        // 2. Compute Suspension Spring + Asymmetric Damper + Anti-Roll Bar Forces
        // --------------------------------------------------------------------
        let arb_front = (compressions[0] - compressions[1]) * self.config.front_arb_k;
        let arb_rear = (compressions[2] - compressions[3]) * self.config.rear_arb_k;
        let arb_forces = [arb_front, -arb_front, arb_rear, -arb_rear];

        let mut total_force = Vec3::ZERO;
        let mut total_torque = Vec3::ZERO;
        let com_world = pos + rot * Vec3::new(0.0, 0.48, 0.0);

        let is_braking = raw_throttle < -0.1 && v_fwd > 3.0;
        let max_speed = if boosting {
            self.config.nitro_max_speed_ms
        } else {
            self.config.max_speed_ms
        };

        // 7-speed close-ratio DCT supercar gearbox & RPM tracking (crisp 80ms upshift cut!)
        self.shift_cooldown = (self.shift_cooldown - dt).max(0.0);
        let speed_abs = v_fwd.abs();
        let wheel_omega = speed_abs / self.config.wheel_radius;
        if v_fwd < -1.0 && self.brake_filtered > 0.1 {
            self.telemetry.gear = -1;
            self.telemetry.rpm = (1300.0 + speed_abs * 190.0).clamp(1150.0, 6800.0);
        } else {
            if self.telemetry.gear < 1 {
                self.telemetry.gear = 1;
            }
            let gear_idx = (self.telemetry.gear as usize - 1).min(GEAR_RATIOS.len() - 1);
            let idle_load = 1050.0 + self.throttle_filtered * 420.0;
            let target_rpm = (wheel_omega * GEAR_RATIOS[gear_idx] * FINAL_DRIVE * 9.5493)
                .clamp(idle_load, 8750.0);
            self.telemetry.rpm += (target_rpm - self.telemetry.rpm) * (dt * 15.0).min(1.0);
            if self.shift_cooldown <= 0.0 {
                if self.telemetry.rpm > 8150.0
                    && (self.telemetry.gear as usize) < GEAR_RATIOS.len()
                    && self.throttle_filtered > 0.1
                {
                    self.telemetry.gear += 1;
                    self.shift_cooldown = 0.18;
                } else if self.telemetry.rpm < 3400.0 && self.telemetry.gear > 1 {
                    self.telemetry.gear -= 1;
                    self.shift_cooldown = 0.18;
                }
            }
        }

        let shift_cut = if self.shift_cooldown > 0.11 { 0.48 } else { 1.0 };
        let rpm_norm = ((self.telemetry.rpm - 1050.0) / 7700.0).clamp(0.0, 1.0);
        let torque_curve = 0.76 + 0.38 * (rpm_norm * std::f32::consts::PI).sin();

        // --------------------------------------------------------------------
        // 3. Per-Wheel Pacejka Combined-Slip Tire Forces & Weight Transfer
        // --------------------------------------------------------------------
        for i in 0..4 {
            let is_front = i < 2;
            let is_left = i % 2 == 0;
            let mount_local = self.config.wheel_mounts[i];
            let mount_world = pos + rot * mount_local;

            // Natural proportional counter-steer assist during slides + true Ackermann geometry!
            let counter_assist = if is_front && slip_angle.abs() > 0.08 && speed > 14.0 {
                (slip_angle * if drifting_now { 0.38 } else { 0.18 }).clamp(-0.32, 0.32)
            } else {
                0.0
            };
            let base_steer = -self.steer_filtered * self.config.max_steer_rad + counter_assist;
            // Inner wheel turns ~11% tighter than outer wheel (authentic Ackermann steering linkage!)
            let ackermann = if is_front {
                let is_inner = (base_steer > 0.0 && is_left) || (base_steer < 0.0 && !is_left);
                if is_inner { 1.07 } else { 0.94 }
            } else {
                1.0
            };
            let wheel_steer_rad = if is_front {
                (base_steer * ackermann).clamp(-0.56, 0.56)
            } else {
                0.0
            };

            let comp = compressions[i];
            let comp_vel = (comp - self.prev_compressions[i]) / dt;
            self.prev_compressions[i] = comp;

            let hub_y = mount_local.y - (self.config.suspension_rest_len - comp);
            self.wheels[i].local_offset = Vec3::new(mount_local.x, hub_y, mount_local.z);
            self.wheels[i].steer_rad = wheel_steer_rad;
            self.wheels[i].compression = comp;
            self.wheels[i].compression_ratio = (comp / self.config.suspension_max_travel).clamp(0.0, 1.0);
            self.wheels[i].spin_rad += (v_fwd / self.config.wheel_radius) * dt;

            let Some(hit) = hits[i] else {
                self.wheels[i].grounded = false;
                self.wheels[i].normal_load_n = 0.0;
                self.wheels[i].slip_angle = 0.0;
                self.wheels[i].slip_ratio = 0.0;
                continue;
            };

            let props = hit.surface.properties();
            self.wheels[i].grounded = true;
            self.wheels[i].contact_point = hit.point;
            self.wheels[i].contact_normal = hit.normal;
            self.wheels[i].surface = hit.surface;

            let spring_k = if is_front {
                self.config.front_spring_k
            } else {
                self.config.rear_spring_k
            };
            let damp_c = if comp_vel >= 0.0 {
                self.config.bump_damping
            } else {
                self.config.rebound_damping
            };
            // Progressive bump-stop near full compression prevents chassis bottom-out
            let bump_stop = if comp > self.config.suspension_max_travel * 0.82 {
                (comp - self.config.suspension_max_travel * 0.82) * spring_k * 3.8
            } else {
                0.0
            };

            let normal_load = (spring_k * comp + damp_c * comp_vel + bump_stop + arb_forces[i])
                .clamp(0.0, 22_000.0);
            self.wheels[i].normal_load_n = normal_load;

            // Apply suspension force at the actual wheel mount point -> authentic pitch/roll/curb bounce!
            let susp_force = hit.normal * normal_load;
            total_force += susp_force;
            total_torque += (mount_world - com_world).cross(susp_force);

            // Compute wheel-oriented forward & right basis projected onto the road contact plane
            let wheel_rot = rot * Quat::from_rotation_y(wheel_steer_rad);
            let w_fwd = (wheel_rot * Vec3::Z)
                .reject_from(hit.normal)
                .normalize_or_zero();
            let w_right = w_fwd.cross(hit.normal).normalize_or_zero();

            // Exact point velocity at tire contact patch: v_wheel = v_cm + omega x r
            let r_contact = hit.point - com_world;
            let vel_at_patch = linvel + angvel.cross(r_contact);
            let vw_long = vel_at_patch.dot(w_fwd);
            let vw_lat = vel_at_patch.dot(w_right);

            // Slip angle & Pacejka Magic Formula lateral tire force
            let alpha = vw_lat.atan2(vw_long.abs().max(1.8));
            self.wheels[i].slip_angle = alpha;

            let mut grip = props.grip_mul;
            if !is_front && want_drift && speed > 14.0 {
                // Hydraulic drift handbrake smoothly releases rear lateral bite
                grip *= 0.66;
            } else if !is_front && drifting_now {
                grip *= 0.78;
            } else if is_front && drifting_now {
                grip *= 1.08;
            }

            let bx = self.config.pacejka_b * alpha;
            let pacejka_norm = self.config.pacejka_d
                * (self.config.pacejka_c * (bx - self.config.pacejka_e * (bx - bx.atan())).atan())
                    .sin();

            // Smooth low-speed lateral damping so car rests dead-still at 0 km/h with zero micro-jitter
            let low_speed_blend = (speed / 2.5).clamp(0.0, 1.0);
            let mut f_lat = -normal_load * grip * pacejka_norm * low_speed_blend
                - vw_lat * normal_load * 0.22 * (1.0 - low_speed_blend);

            // Longitudinal ABS brake / drive / realistic engine braking (brake priority -> instant Brembo bite!)
            let mut f_long = -vw_long * props.rolling_drag * (normal_load / 3200.0);
            if self.brake_filtered > 0.03 {
                if vw_long > 1.6 {
                    // 64% front / 36% rear ABS-modulated brake bias -> authentic nose-dive + crisp trail-braking!
                    let brake_bias = if is_front { 0.64 } else { 0.36 };
                    let abs_pulse = if speed > 12.0 && self.brake_filtered > 0.75 {
                        0.92 + 0.08 * (self.curb_phase * 2.4).sin()
                    } else {
                        1.0
                    };
                    f_long -= self.brake_filtered * self.config.peak_brake_force * brake_bias * 0.5 * abs_pulse;
                    self.wheels[i].slip_ratio = -0.32 * self.brake_filtered;
                } else if vw_long > -18.0 {
                    let rev_split = if is_front { 0.25 } else { 0.75 };
                    f_long -= self.brake_filtered * 11_000.0 * rev_split * 0.5;
                    self.wheels[i].slip_ratio = -0.15;
                }
            } else if self.throttle_filtered > 0.03 && vw_long < max_speed {
                let drive_split = if is_front { 0.24 } else { 0.76 };
                let boost_mul = if boosting { 1.56 } else { 1.0 };
                let speed_taper = (1.0 - (vw_long / max_speed).max(0.0).powi(3)).clamp(0.16, 1.0);
                // Gentle wet-surface Traction Control modulation prevents wild spin on puddles
                let tc_mod = if hit.surface == SurfaceMaterial::StandingPuddle && !want_drift {
                    0.82
                } else {
                    1.0
                };
                f_long += self.config.peak_drive_force
                    * drive_split
                    * 0.5
                    * self.throttle_filtered
                    * torque_curve
                    * shift_cut
                    * boost_mul
                    * speed_taper
                    * tc_mod;
                self.wheels[i].slip_ratio = (self.throttle_filtered * 0.24 * boost_mul).min(1.0);
            } else if coast_only {
                f_long -= vw_long * 420.0;
                self.wheels[i].slip_ratio = 0.0;
            } else {
                // Authentic off-throttle engine braking (naturally loads front tires for smooth corner turn-in!)
                if !is_front && vw_long > 2.5 {
                    f_long -= (420.0 + rpm_norm * 980.0) * 0.5;
                }
                self.wheels[i].slip_ratio = 0.0;
            }

            // Hydraulic rear handbrake braking pulse when initiating drift with Space
            if !is_front && want_drift && vw_long > 12.0 && slip_angle.abs() < 0.26 {
                f_long -= 3_400.0;
            }

            // Combined-slip traction circle clamp
            let max_tire_f = normal_load * grip * self.config.pacejka_d * 1.18;
            let mag = (f_long * f_long + f_lat * f_lat).sqrt();
            if mag > max_tire_f && max_tire_f > 1.0 {
                let s = max_tire_f / mag;
                f_long *= s;
                f_lat *= s;
            }

            let tire_force = w_fwd * f_long + w_right * f_lat;
            total_force += tire_force;

            // Realistic motorsport roll-center lever arm (`0.22m` above contact patch):
            // produces unmistakable authentic dive on braking, squat on launch & sweeping body roll!
            let roll_center_point = hit.point + hit.normal * 0.22;
            total_torque += (roll_center_point - com_world).cross(tire_force);
        }

        // --------------------------------------------------------------------
        // 4. Aerodynamic Drag, Speed Downforce & Natural Grand-Touring Stability Control (ESC)
        // --------------------------------------------------------------------
        if speed > 0.5 {
            let drag = -linvel.normalize() * (self.config.drag_coeff * speed * speed);
            let downforce = -chassis_up * (self.config.downforce_coeff * speed * speed);
            total_force += drag + downforce;
        }

        if grounded_count >= 2 {
            // Natural Proportional Electronic Stability & Drift-Angle Envelope:
            //   - Lets Pacejka tires and weight transfer dictate natural cornering & slides
            //   - Smoothly damps excessive yaw rate and catches over-rotation beyond ~40 deg
            let yaw_rate = angvel.dot(chassis_up);
            if drifting_now {
                let target_yaw = (-self.steer_filtered * 1.42 - slip_angle * 0.45).clamp(-1.7, 1.7);
                let yaw_err = target_yaw - yaw_rate;
                total_torque += chassis_up * (yaw_err * 1_650.0);
                // Smooth slip-angle envelope catch prevents abrupt 180-deg spinouts on keyboard
                if slip_angle.abs() > 0.68 {
                    let excess = slip_angle.signum() * (slip_angle.abs() - 0.68);
                    total_torque += chassis_up * (excess * 3_800.0);
                }
                if v_fwd < max_speed * 0.88 && self.throttle_filtered > 0.15 {
                    total_force += chassis_fwd * (2_600.0 * self.throttle_filtered);
                }
            } else {
                // Poised high-speed directional stability & progressive yaw damping
                total_torque -= chassis_up * (yaw_rate * (920.0 + speed * 8.5));
            }
        }

        // Anti-flip uprighting guard if a wild barrier hit tilts chassis beyond 42 deg
        let up_dot = chassis_up.dot(Vec3::Y);
        if up_dot < 0.74 {
            let corr_axis = chassis_up.cross(Vec3::Y);
            total_torque += corr_axis * 16_000.0;
        }

        // Commit accumulated forces & torques into Rapier3D rigid body
        if let Some(rb) = world.bodies.get_mut(self.body) {
            rb.reset_forces(true);
            rb.reset_torques(true);
            rb.add_force(vector![total_force.x, total_force.y, total_force.z], true);
            rb.add_torque(vector![total_torque.x, total_torque.y, total_torque.z], true);
        }

        // Update G-force & surface telemetry
        let accel = (linvel - self.prev_vel) / dt;
        self.prev_vel = linvel;

        self.telemetry.speed_ms = speed;
        self.telemetry.speed_kmh = speed * 3.6;
        self.telemetry.forward_speed_ms = v_fwd;
        self.telemetry.slip_angle = slip_angle;
        self.telemetry.steer_visual = self.steer_filtered;
        self.telemetry.is_drifting = drifting_now;
        self.telemetry.is_boosting = boosting;
        self.telemetry.is_braking = is_braking;
        self.telemetry.grounded_wheels = grounded_count;
        self.telemetry.on_curb = any_curb;
        self.telemetry.on_puddle = any_puddle;
        self.telemetry.curb_rumble = if any_curb && speed > 5.0 {
            (speed / 55.0).clamp(0.15, 1.0)
        } else {
            0.0
        };
        self.telemetry.lateral_g = self.telemetry.lateral_g * 0.85 + (accel.dot(chassis_right) / 9.81) * 0.15;
        self.telemetry.long_g = self.telemetry.long_g * 0.85 + (accel.dot(chassis_fwd) / 9.81) * 0.15;
        self.telemetry.last_impact = world.strongest_contact_for(self.collider);
    }

    /// Applies a 3D world-space linear impulse directly to the Rapier3D chassis (e.g., Boost Pads).
    pub fn apply_impulse(&self, world: &mut PhysicsWorld, impulse: Vec3) {
        if let Some(rb) = world.bodies.get_mut(self.body) {
            rb.apply_impulse(vector![impulse.x, impulse.y, impulse.z], true);
        }
    }

    /// Gently applies a tangential nudge + velocity damp if the car ever leaves road bounds
    /// (failsafe recovery for extreme collisions).
    pub fn clamp_if_escaped(&mut self, world: &mut PhysicsWorld, safe_pos: Vec3, safe_yaw: f32) {
        if let Some(rb) = world.bodies.get_mut(self.body) {
            let rot = Quat::from_rotation_y(safe_yaw);
            rb.set_position(to_rapier_iso(safe_pos, rot), true);
            let v = rb.linvel();
            rb.set_linvel(vector![v.x * 0.45, 0.0, v.z * 0.45], true);
            rb.set_angvel(vector![0.0, 0.0, 0.0], true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::PHYSICS_FIXED_DT;

    fn build_flat_test_world() -> PhysicsWorld {
        let mut world = PhysicsWorld::new();
        let verts = vec![
            Vec3::new(-400.0, 0.0, -400.0),
            Vec3::new(-400.0, 0.0, 400.0),
            Vec3::new(400.0, 0.0, 400.0),
            Vec3::new(400.0, 0.0, -400.0),
        ];
        let indices = vec![[0, 1, 2], [0, 2, 3]];
        world.add_static_trimesh(
            &verts,
            &indices,
            vec![SurfaceMaterial::WetAsphalt, SurfaceMaterial::WetAsphalt],
            0.7,
            0.1,
        );
        world
    }

    #[test]
    fn four_wheel_suspension_settles_at_equilibrium_and_accelerates_through_gears() {
        let mut world = build_flat_test_world();
        let mut rig = VehicleRig::spawn(
            &mut world,
            Vec3::new(0.0, 0.30, 0.0),
            Quat::IDENTITY,
            VehicleConfig::default(),
        );

        let idle = InputState::default();
        // Settle 1.0 second on 4-wheel springs
        for _ in 0..120 {
            rig.apply_forces(&mut world, &idle, false, false, PHYSICS_FIXED_DT);
            world.step_substep();
        }
        assert_eq!(rig.telemetry.grounded_wheels, 4, "All 4 wheels must be grounded at rest");
        for w in &rig.wheels {
            assert!(
                w.compression > 0.05 && w.compression < 0.25,
                "Wheel compression {} out of equilibrium range",
                w.compression
            );
            assert!(w.normal_load_n > 2000.0, "Wheel normal load too low: {}", w.normal_load_n);
        }

        // Full throttle for 3.0 seconds
        let mut gas = InputState::default();
        gas.set_key_code("KeyW", true);
        for _ in 0..360 {
            rig.apply_forces(&mut world, &gas, false, false, PHYSICS_FIXED_DT);
            world.step_substep();
        }
        assert!(
            rig.telemetry.speed_kmh > 130.0,
            "Expected rapid hypercar launch (>130 km/h), got {}",
            rig.telemetry.speed_kmh
        );
        assert!(
            rig.telemetry.gear >= 2,
            "Expected automatic upshift beyond 1st gear, got gear {}",
            rig.telemetry.gear
        );
    }

    #[test]
    fn braking_shifts_normal_load_to_front_axle_weight_transfer() {
        let mut world = build_flat_test_world();
        let mut rig = VehicleRig::spawn(
            &mut world,
            Vec3::new(0.0, 0.25, 0.0),
            Quat::IDENTITY,
            VehicleConfig::default(),
        );
        let mut gas = InputState::default();
        gas.set_key_code("KeyW", true);
        for _ in 0..240 {
            rig.apply_forces(&mut world, &gas, false, false, PHYSICS_FIXED_DT);
            world.step_substep();
        }

        let mut brake = InputState::default();
        brake.set_key_code("KeyS", true);
        for _ in 0..30 {
            rig.apply_forces(&mut world, &brake, false, false, PHYSICS_FIXED_DT);
            world.step_substep();
        }

        let front_load = rig.wheels[0].normal_load_n + rig.wheels[1].normal_load_n;
        let rear_load = rig.wheels[2].normal_load_n + rig.wheels[3].normal_load_n;
        assert!(
            front_load > rear_load * 1.15,
            "Expected forward weight transfer under braking (front={front_load}, rear={rear_load})"
        );
    }

    #[test]
    fn rapier3d_enhanced_determinism_produces_bit_exact_trajectories() {
        let run_sim = || {
            let mut world = build_flat_test_world();
            let mut rig = VehicleRig::spawn(
                &mut world,
                Vec3::new(0.0, 0.25, 0.0),
                Quat::IDENTITY,
                VehicleConfig::default(),
            );
            let mut inp = InputState::default();
            inp.set_key_code("KeyW", true);
            for step in 0..240 {
                if step > 100 {
                    inp.set_key_code("KeyD", true);
                    inp.set_key_code("Space", true);
                }
                rig.apply_forces(&mut world, &inp, step > 160, false, PHYSICS_FIXED_DT);
                world.step_substep();
            }
            rig.current_pose(&world)
        };

        let (pos_a, rot_a) = run_sim();
        let (pos_b, rot_b) = run_sim();
        assert_eq!(pos_a.to_array(), pos_b.to_array(), "Physics position must be bit-exact");
        assert_eq!(rot_a.to_array(), rot_b.to_array(), "Physics rotation must be bit-exact");
    }

    #[test]
    fn vehicle_knocks_dynamic_safety_bollard_prop() {
        let mut world = build_flat_test_world();
        let bollard_idx = world.spawn_dynamic_prop(
            Vec3::new(0.0, 0.45, 14.0),
            Quat::IDENTITY,
            Vec3::new(0.18, 0.45, 0.18),
            8.0,
        );
        let mut rig = VehicleRig::spawn(
            &mut world,
            Vec3::new(0.0, 0.25, 0.0),
            Quat::IDENTITY,
            VehicleConfig::default(),
        );
        let mut gas = InputState::default();
        gas.set_key_code("KeyW", true);
        for _ in 0..200 {
            rig.apply_forces(&mut world, &gas, false, false, PHYSICS_FIXED_DT);
            world.step_substep();
        }
        let m = world.dynamic_prop_matrix(bollard_idx, 1.0);
        let bollard_pos = m.w_axis.truncate();
        assert!(
            bollard_pos.distance(Vec3::new(0.0, 0.45, 14.0)) > 2.0,
            "Expected safety bollard to launch on impact, stayed at {:?}",
            bollard_pos
        );
    }
}
