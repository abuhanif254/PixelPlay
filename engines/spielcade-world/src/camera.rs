//! Spielcade Engine v3.0 — Phase 2, Day 14: Seamless Dual-Mode Cinema Camera Rig
//!
//! Unifies GTA-style Driving cameras (`CHASE`, `WIDE`, `HOOD`, `COCKPIT`, `DRONE`) and
//! On-Foot 3rd-Person Orbit cameras (`SHOULDER`, `ORBIT`) with:
//! - Full 360-degree mouse-look yaw & clamped vertical pitch (`-24°..+48°`) + `Q`/`G` keyboard orbit
//! - Smooth auto-recentering free-look while driving (`1.6s` release grace)
//! - Silky cubic ease-in-out interpolation across Driving ↔ On-Foot vehicle transitions
//! - Dynamic speed-reactive FOV (`54°` walking → `60°` sprinting, `55°` cruise → `66°` Nitro)
//! - Dual-speed boom spring: instant inward pull-in on wall collision + smooth recovery when clear!

use glam::{Quat, Vec3};

/// Driving camera presets cycled via `C` while inside a vehicle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DrivingCamMode {
    #[default]
    Chase,
    Wide,
    Hood,
    Cockpit,
    Drone,
}

impl DrivingCamMode {
    #[inline]
    pub fn next(self) -> Self {
        match self {
            Self::Chase => Self::Wide,
            Self::Wide => Self::Hood,
            Self::Hood => Self::Cockpit,
            Self::Cockpit => Self::Drone,
            Self::Drone => Self::Chase,
        }
    }

    #[inline]
    pub fn label(self) -> &'static str {
        match self {
            Self::Chase => "CHASE",
            Self::Wide => "WIDE",
            Self::Hood => "HOOD",
            Self::Cockpit => "COCKPIT",
            Self::Drone => "DRONE",
        }
    }

    /// Returns `true` for rigid first-person/hood mounts (no lag or wall pull-in!).
    #[inline]
    pub fn is_rigid_mount(self) -> bool {
        matches!(self, Self::Hood | Self::Cockpit)
    }
}

/// On-foot third-person camera presets cycled via `C` while walking/sprinting on Dhaka footpaths.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum OnFootCamMode {
    #[default]
    Shoulder,
    Orbit,
}

impl OnFootCamMode {
    #[inline]
    pub fn next(self) -> Self {
        match self {
            Self::Shoulder => Self::Orbit,
            Self::Orbit => Self::Shoulder,
        }
    }

    #[inline]
    pub fn label(self) -> &'static str {
        match self {
            Self::Shoulder => "SHOULDER",
            Self::Orbit => "ORBIT",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CameraRigInput {
    pub dt: f32,
    pub seated_in_car: bool,
    pub car_pos: Vec3,
    pub car_rot: Quat,
    pub car_speed_kmh: f32,
    pub car_is_boosting: bool,
    pub car_steer_visual: f32,
    pub on_foot_pos: Vec3,
    pub on_foot_yaw: f32,
    pub on_foot_speed_ms: f32,
    pub pointer_dx: f32,
    pub pointer_dy: f32,
    pub orbit_key_delta: f32,
    pub cycle_cam_pressed: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct CameraRigOutput {
    pub pivot: Vec3,
    pub desired_eye: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub fov_y_rad: f32,
    pub allow_wall_pull_in: bool,
    pub is_rigid_mount: bool,
    pub mode_label: &'static str,
}

pub const MODE_TRANSITION_DURATION_SEC: f32 = 0.65;
pub const DRIVING_ORBIT_RECENTER_DELAY_SEC: f32 = 1.60;
pub const MIN_ON_FOOT_PITCH_RAD: f32 = -0.42; // -24 deg (look up at Dhaka high-rises & Clock Tower!)
pub const MAX_ON_FOOT_PITCH_RAD: f32 = 0.84;  // +48 deg (look down across footpath & crosswalk!)

pub struct CinemaCameraRig {
    pub driving_mode: DrivingCamMode,
    pub on_foot_mode: OnFootCamMode,
    pub on_foot_yaw: f32,
    pub on_foot_pitch: f32,
    pub driving_orbit_yaw_offset: f32,
    pub driving_orbit_pitch: f32,
    driving_orbit_idle_sec: f32,
    was_seated_in_car: bool,
    mode_transition_t: f32,
    trans_from_eye: Vec3,
    trans_from_target: Vec3,
    trans_from_fov: f32,
    pub smooth_eye: Vec3,
    pub smooth_target: Vec3,
    pub smooth_fov_rad: f32,
    current_boom_dist: f32,
}

impl CinemaCameraRig {
    pub fn new(initial_eye: Vec3, initial_target: Vec3, initial_yaw: f32) -> Self {
        let base_fov = 55.0_f32.to_radians();
        Self {
            driving_mode: DrivingCamMode::Chase,
            on_foot_mode: OnFootCamMode::Shoulder,
            on_foot_yaw: initial_yaw,
            on_foot_pitch: 0.16,
            driving_orbit_yaw_offset: 0.0,
            driving_orbit_pitch: 0.0,
            driving_orbit_idle_sec: 0.0,
            was_seated_in_car: true,
            mode_transition_t: 1.0,
            trans_from_eye: initial_eye,
            trans_from_target: initial_target,
            trans_from_fov: base_fov,
            smooth_eye: initial_eye,
            smooth_target: initial_target,
            smooth_fov_rad: base_fov,
            current_boom_dist: 7.2,
        }
    }

    pub fn reset(&mut self, eye: Vec3, target: Vec3, yaw: f32) {
        let base_fov = 55.0_f32.to_radians();
        self.driving_mode = DrivingCamMode::Chase;
        self.on_foot_mode = OnFootCamMode::Shoulder;
        self.on_foot_yaw = yaw;
        self.on_foot_pitch = 0.16;
        self.driving_orbit_yaw_offset = 0.0;
        self.driving_orbit_pitch = 0.0;
        self.driving_orbit_idle_sec = 0.0;
        self.was_seated_in_car = true;
        self.mode_transition_t = 1.0;
        self.trans_from_eye = eye;
        self.trans_from_target = target;
        self.trans_from_fov = base_fov;
        self.smooth_eye = eye;
        self.smooth_target = target;
        self.smooth_fov_rad = base_fov;
        self.current_boom_dist = 7.2;
    }

    /// Synchronizes on-foot orbit heading cleanly when stepping out of a vehicle.
    pub fn align_on_foot_yaw(&mut self, yaw: f32) {
        self.on_foot_yaw = yaw;
        self.on_foot_pitch = 0.16;
    }

    #[inline]
    pub fn on_foot_camera_yaw(&self) -> f32 {
        self.on_foot_yaw
    }

    #[inline]
    pub fn is_cockpit_view(&self, seated_in_car: bool) -> bool {
        seated_in_car && self.driving_mode == DrivingCamMode::Cockpit
    }

    #[inline]
    pub fn is_transitioning(&self) -> bool {
        self.mode_transition_t < 0.999
    }

    /// Stage 1: Processes mouse-look, `Q`/`G` orbit, camera mode switches & Driving↔OnFoot blends,
    /// returning the unobstructed `pivot` & `desired_eye` ready for Rapier3D sphere-cast wall pull-in.
    pub fn compute_desired(&mut self, inp: &CameraRigInput) -> CameraRigOutput {
        let dt = inp.dt.clamp(1.0 / 240.0, 0.05);

        // Trigger silky dual-mode blend whenever switching between Driving and On-Foot/Exiting/Entering
        if inp.seated_in_car != self.was_seated_in_car {
            self.trans_from_eye = self.smooth_eye;
            self.trans_from_target = self.smooth_target;
            self.trans_from_fov = self.smooth_fov_rad;
            self.mode_transition_t = 0.0;
            if !inp.seated_in_car {
                // Pop cleanly out of rigid 1st-person Cockpit/Hood view when stepping onto Dhaka's footpaths
                if self.driving_mode.is_rigid_mount() {
                    self.driving_mode = DrivingCamMode::Chase;
                }
                let look_xz = Vec3::new(
                    self.smooth_target.x - self.smooth_eye.x,
                    0.0,
                    self.smooth_target.z - self.smooth_eye.z,
                );
                if look_xz.length_squared() > 0.04 {
                    self.on_foot_yaw = look_xz.x.atan2(look_xz.z);
                } else {
                    self.on_foot_yaw = inp.on_foot_yaw;
                }
                self.on_foot_pitch = 0.16;
            } else {
                self.driving_orbit_yaw_offset = 0.0;
                self.driving_orbit_pitch = 0.0;
            }
            self.was_seated_in_car = inp.seated_in_car;
        }

        if inp.cycle_cam_pressed {
            if inp.seated_in_car {
                self.driving_mode = self.driving_mode.next();
                self.driving_orbit_yaw_offset = 0.0;
                self.driving_orbit_pitch = 0.0;
            } else {
                self.on_foot_mode = self.on_foot_mode.next();
            }
        }

        let mouse_yaw_sens = 0.0052_f32;
        let mouse_pitch_sens = 0.0042_f32;
        let has_manual_orbit =
            inp.pointer_dx.abs() > 0.01 || inp.pointer_dy.abs() > 0.01 || inp.orbit_key_delta.abs() > 0.01;

        if !inp.seated_in_car {
            // GTA-style 3rd-Person On-Foot Orbit Cam (mouse-look drag + Q/G orbit!)
            self.on_foot_yaw = (self.on_foot_yaw - inp.pointer_dx * mouse_yaw_sens + inp.orbit_key_delta * dt * 2.15)
                .rem_euclid(std::f32::consts::TAU);
            self.on_foot_pitch = (self.on_foot_pitch + inp.pointer_dy * mouse_pitch_sens)
                .clamp(MIN_ON_FOOT_PITCH_RAD, MAX_ON_FOOT_PITCH_RAD);

            let (boom_dist, shoulder_right, pivot_h, base_fov_deg) = match self.on_foot_mode {
                OnFootCamMode::Shoulder => (3.85_f32, 0.56_f32, 1.56_f32, 54.0_f32),
                OnFootCamMode::Orbit => (5.65_f32, 0.28_f32, 1.62_f32, 57.0_f32),
            };
            let sprint_t = ((inp.on_foot_speed_ms - 3.3) / 3.45).clamp(0.0, 1.0);
            let desired_fov = (base_fov_deg + sprint_t * 6.0).to_radians();

            let cos_p = self.on_foot_pitch.cos();
            let sin_p = self.on_foot_pitch.sin();
            let sin_y = self.on_foot_yaw.sin();
            let cos_y = self.on_foot_yaw.cos();

            // Forward viewing direction along yaw & pitch; camera sits behind pivot along `-view_dir`
            let flat_fwd = Vec3::new(sin_y, 0.0, cos_y);
            let flat_right = Vec3::new(-flat_fwd.z, 0.0, flat_fwd.x);
            let back_dir = Vec3::new(-sin_y * cos_p, sin_p, -cos_y * cos_p).normalize_or_zero();

            let pivot = inp.on_foot_pos + Vec3::Y * pivot_h + flat_right * shoulder_right;
            let desired_eye = pivot + back_dir * (boom_dist + sprint_t * 0.45);
            let target = pivot + Vec3::new(sin_y * cos_p, -sin_p * 0.65, cos_y * cos_p) * 9.0;

            return CameraRigOutput {
                pivot,
                desired_eye,
                target,
                up: Vec3::Y,
                fov_y_rad: desired_fov,
                allow_wall_pull_in: true,
                is_rigid_mount: false,
                mode_label: self.on_foot_mode.label(),
            };
        }

        // Driving Mode Free-Look Orbit (with smooth GTA auto-recenter when driving forward!)
        if !self.driving_mode.is_rigid_mount() {
            if has_manual_orbit {
                self.driving_orbit_yaw_offset = (self.driving_orbit_yaw_offset
                    - inp.pointer_dx * mouse_yaw_sens
                    + inp.orbit_key_delta * dt * 2.0)
                    .clamp(-2.85, 2.85);
                self.driving_orbit_pitch = (self.driving_orbit_pitch + inp.pointer_dy * mouse_pitch_sens)
                    .clamp(-0.18, 0.52);
                self.driving_orbit_idle_sec = 0.0;
            } else {
                self.driving_orbit_idle_sec += dt;
                if self.driving_orbit_idle_sec >= DRIVING_ORBIT_RECENTER_DELAY_SEC && inp.car_speed_kmh > 8.0 {
                    let recenter = (dt * 3.8).min(1.0);
                    self.driving_orbit_yaw_offset += (0.0 - self.driving_orbit_yaw_offset) * recenter;
                    self.driving_orbit_pitch += (0.0 - self.driving_orbit_pitch) * recenter;
                }
            }
        }

        let fwd = (inp.car_rot * Vec3::Z).normalize_or_zero();
        let right = (inp.car_rot * (-Vec3::X)).normalize_or_zero();
        let car_up = (inp.car_rot * Vec3::Y).normalize_or_zero();
        let speed_fac = (inp.car_speed_kmh / 160.0).clamp(0.0, 1.0);
        let boost_fov = if inp.car_is_boosting { 6.5_f32 } else { 0.0 };

        // Apply optional manual orbit yaw around Y to Chase/Wide/Drone viewing vector
        let orbit_rot = Quat::from_rotation_y(self.driving_orbit_yaw_offset);
        let orb_fwd = (orbit_rot * Vec3::new(fwd.x, 0.0, fwd.z)).normalize_or_zero();
        let pitch_lift = self.driving_orbit_pitch * 4.2;

        match self.driving_mode {
            DrivingCamMode::Chase => {
                let pivot = inp.car_pos + Vec3::Y * 1.45;
                let boom = 7.05 + speed_fac * 0.95 + if inp.car_is_boosting { 0.55 } else { 0.0 };
                let desired_eye = pivot - orb_fwd * boom + Vec3::Y * (1.05 + pitch_lift) - right * (inp.car_steer_visual * 0.65);
                let target = inp.car_pos + orb_fwd * 8.2 + Vec3::Y * 1.05 + right * (inp.car_steer_visual * 1.4);
                CameraRigOutput {
                    pivot,
                    desired_eye,
                    target,
                    up: Vec3::Y,
                    fov_y_rad: (55.0 + speed_fac * 6.5 + boost_fov).to_radians(),
                    allow_wall_pull_in: true,
                    is_rigid_mount: false,
                    mode_label: self.driving_mode.label(),
                }
            }
            DrivingCamMode::Wide => {
                let pivot = inp.car_pos + Vec3::Y * 1.65;
                let boom = 11.4 + speed_fac * 1.4;
                let desired_eye = pivot - orb_fwd * boom + Vec3::Y * (2.85 + pitch_lift);
                let target = inp.car_pos + orb_fwd * 10.5 + Vec3::Y * 1.35;
                CameraRigOutput {
                    pivot,
                    desired_eye,
                    target,
                    up: Vec3::Y,
                    fov_y_rad: (57.0 + speed_fac * 5.5 + boost_fov).to_radians(),
                    allow_wall_pull_in: true,
                    is_rigid_mount: false,
                    mode_label: self.driving_mode.label(),
                }
            }
            DrivingCamMode::Hood => {
                // Low aerodynamic Hood Cam looking over the crimson VX-09 front hood onto Dhaka avenues!
                let eye = inp.car_pos + inp.car_rot * Vec3::new(0.0, 1.04, 0.72);
                let target = inp.car_pos + inp.car_rot * Vec3::new(0.0, 0.86, 16.0);
                CameraRigOutput {
                    pivot: eye,
                    desired_eye: eye,
                    target,
                    up: car_up,
                    fov_y_rad: (60.0 + speed_fac * 5.0 + boost_fov).to_radians(),
                    allow_wall_pull_in: false,
                    is_rigid_mount: true,
                    mode_label: self.driving_mode.label(),
                }
            }
            DrivingCamMode::Cockpit => {
                // First-person RHD Cockpit Cam behind the live-rotating carbon steering wheel & gauges!
                let eye = inp.car_pos + inp.car_rot * Vec3::new(-0.35, 0.90, -0.25);
                let target = inp.car_pos + inp.car_rot * Vec3::new(-0.35, 0.78, 12.0);
                CameraRigOutput {
                    pivot: eye,
                    desired_eye: eye,
                    target,
                    up: car_up,
                    fov_y_rad: (58.0 + speed_fac * 3.5 + boost_fov * 0.6).to_radians(),
                    allow_wall_pull_in: false,
                    is_rigid_mount: true,
                    mode_label: self.driving_mode.label(),
                }
            }
            DrivingCamMode::Drone => {
                let pivot = inp.car_pos + Vec3::Y * 2.2;
                let desired_eye = pivot - orb_fwd * 18.5 + Vec3::Y * (9.5 + pitch_lift);
                let target = inp.car_pos + orb_fwd * 13.5 + Vec3::Y * 1.0;
                CameraRigOutput {
                    pivot,
                    desired_eye,
                    target,
                    up: Vec3::Y,
                    fov_y_rad: 54.0_f32.to_radians(),
                    allow_wall_pull_in: true,
                    is_rigid_mount: false,
                    mode_label: self.driving_mode.label(),
                }
            }
        }
    }

    /// Stage 2: Applies instant wall collision pull-in / smooth boom recovery and cubic
    /// Driving↔OnFoot transition blending, returning final `(eye, target, up, fov_y_rad)`.
    pub fn finalize_with_collision(
        &mut self,
        out: &CameraRigOutput,
        resolved_eye: Vec3,
        clipped: bool,
        dt: f32,
    ) -> (Vec3, Vec3, Vec3, f32) {
        let dt = dt.clamp(1.0 / 240.0, 0.05);

        if out.is_rigid_mount && self.mode_transition_t >= 0.999 {
            self.smooth_eye = out.desired_eye;
            self.smooth_target = out.target;
            self.smooth_fov_rad += (out.fov_y_rad - self.smooth_fov_rad) * (dt * 8.0).min(1.0);
            return (self.smooth_eye, self.smooth_target, out.up, self.smooth_fov_rad);
        }

        // Dual-speed boom spring: snap inward immediately on building collision, recover smoothly when clear!
        let target_eye = if out.allow_wall_pull_in {
            let to_resolved = resolved_eye - out.pivot;
            let resolved_dist = to_resolved.length();
            if clipped || resolved_dist < self.current_boom_dist {
                // Pull in instantly so zero building interior triangles ever clip the near plane!
                self.current_boom_dist += (resolved_dist - self.current_boom_dist) * (dt * 30.0).min(1.0);
            } else {
                // Smoothly extend boom arm back to full distance once clear of corner/wall
                self.current_boom_dist += (resolved_dist - self.current_boom_dist) * (dt * 4.8).min(1.0);
            }
            if resolved_dist > 0.01 {
                let dir = to_resolved / resolved_dist;
                out.pivot + dir * self.current_boom_dist.min(resolved_dist)
            } else {
                resolved_eye
            }
        } else {
            out.desired_eye
        };

        let follow_rate = if clipped { 24.0 } else { 9.5 };
        self.smooth_eye = self.smooth_eye.lerp(target_eye, (dt * follow_rate).min(1.0));
        self.smooth_target = self.smooth_target.lerp(out.target, (dt * 11.5).min(1.0));
        self.smooth_fov_rad += (out.fov_y_rad - self.smooth_fov_rad) * (dt * 6.5).min(1.0);

        if self.mode_transition_t < 1.0 {
            self.mode_transition_t = (self.mode_transition_t + dt / MODE_TRANSITION_DURATION_SEC).min(1.0);
            let t = self.mode_transition_t;
            let s = t * t * (3.0 - 2.0 * t); // Silky cubic Hermite ease-in-out!
            let eye = self.trans_from_eye.lerp(self.smooth_eye, s);
            let target = self.trans_from_target.lerp(self.smooth_target, s);
            let fov = self.trans_from_fov + (self.smooth_fov_rad - self.trans_from_fov) * s;
            if clipped {
                // Even mid-transition, never allow a wall clip behind the player!
                let safe_mid = resolved_eye.lerp(eye, 0.25);
                return (safe_mid, target, out.up, fov);
            }
            return (eye, target, out.up, fov);
        }

        (self.smooth_eye, self.smooth_target, out.up, self.smooth_fov_rad)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_input(seated: bool) -> CameraRigInput {
        CameraRigInput {
            dt: 1.0 / 60.0,
            seated_in_car: seated,
            car_pos: Vec3::new(0.0, 0.3, 0.0),
            car_rot: Quat::IDENTITY,
            car_speed_kmh: 0.0,
            car_is_boosting: false,
            car_steer_visual: 0.0,
            on_foot_pos: Vec3::new(2.0, 0.16, 0.0),
            on_foot_yaw: 0.0,
            on_foot_speed_ms: 0.0,
            pointer_dx: 0.0,
            pointer_dy: 0.0,
            orbit_key_delta: 0.0,
            cycle_cam_pressed: false,
        }
    }

    #[test]
    fn day14_camera_cycles_5_driving_modes_and_2_on_foot_modes() {
        let mut rig = CinemaCameraRig::new(Vec3::new(0.0, 2.5, -7.2), Vec3::new(0.0, 1.0, 7.5), 0.0);
        let expected = ["WIDE", "HOOD", "COCKPIT", "DRONE", "CHASE"];
        for label in expected {
            let mut inp = base_input(true);
            inp.cycle_cam_pressed = true;
            let out = rig.compute_desired(&inp);
            assert_eq!(out.mode_label, label);
        }
        // Switch to On-Foot and cycle Shoulder -> Orbit -> Shoulder
        let mut foot = base_input(false);
        let out0 = rig.compute_desired(&foot);
        assert_eq!(out0.mode_label, "SHOULDER");
        foot.cycle_cam_pressed = true;
        let out1 = rig.compute_desired(&foot);
        assert_eq!(out1.mode_label, "ORBIT");
    }

    #[test]
    fn day14_mouse_look_clamps_pitch_and_auto_recenters_driving_orbit() {
        let mut rig = CinemaCameraRig::new(Vec3::new(0.0, 2.5, -7.2), Vec3::new(0.0, 1.0, 7.5), 0.0);

        // 1. On-Foot extreme vertical mouse drag clamps cleanly within [-24°, +48°]
        let mut foot = base_input(false);
        foot.pointer_dx = 120.0;
        foot.pointer_dy = 9999.0;
        rig.compute_desired(&foot);
        assert!((rig.on_foot_pitch - MAX_ON_FOOT_PITCH_RAD).abs() < 1e-4);
        foot.pointer_dy = -9999.0;
        rig.compute_desired(&foot);
        assert!((rig.on_foot_pitch - MIN_ON_FOOT_PITCH_RAD).abs() < 1e-4);

        // 2. Driving free-look orbit rotates view, then auto-recenters smoothly when driving forward
        let mut drive = base_input(true);
        drive.pointer_dx = -200.0;
        rig.compute_desired(&drive);
        assert!(rig.driving_orbit_yaw_offset.abs() > 0.5);

        drive.pointer_dx = 0.0;
        drive.car_speed_kmh = 65.0;
        for _ in 0..180 {
            rig.compute_desired(&drive);
        }
        assert!(
            rig.driving_orbit_yaw_offset.abs() < 0.08,
            "Driving orbit must auto-recenter when cruising forward (got {})",
            rig.driving_orbit_yaw_offset
        );
    }

    #[test]
    fn day14_dual_mode_transition_blends_smoothly_and_wall_pull_in_snaps_instantly() {
        let mut rig = CinemaCameraRig::new(Vec3::new(0.0, 2.5, -7.2), Vec3::new(0.0, 1.0, 7.5), 0.0);
        // Step out of car -> triggers smooth 0.65s dual-mode transition!
        let foot = base_input(false);
        let out = rig.compute_desired(&foot);
        assert!(rig.is_transitioning());
        let (mid_eye, _, _, _) = rig.finalize_with_collision(&out, out.desired_eye, false, 0.10);
        // Mid-transition eye should lie cleanly between car cam and on-foot cam (no single-frame teleport!)
        assert!(mid_eye.z < -2.5 && mid_eye.z > -7.2, "Expected smooth mid-blend eye, got {:?}", mid_eye);

        // Finish transition
        for _ in 0..60 {
            let o = rig.compute_desired(&foot);
            rig.finalize_with_collision(&o, o.desired_eye, false, 1.0 / 60.0);
        }
        assert!(!rig.is_transitioning());

        // Simulate Dhaka building wall snapping camera from 3.85m down to 1.2m -> pulls in rapidly!
        let o = rig.compute_desired(&foot);
        let dir = (o.desired_eye - o.pivot).normalize();
        let wall_eye = o.pivot + dir * 1.2;
        let (pulled_eye, _, _, _) = rig.finalize_with_collision(&o, wall_eye, true, 1.0 / 30.0);
        assert!(
            (pulled_eye - o.pivot).length() < 2.2,
            "Wall collision must pull camera inward immediately (dist={})",
            (pulled_eye - o.pivot).length()
        );
    }
}
