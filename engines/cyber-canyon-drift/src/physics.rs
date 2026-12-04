use glam::{Mat4, Quat, Vec2, Vec3};
use spielcade_engine::InputState;

use crate::track::{CyberCanyonTrack, CHECKPOINTS_PER_LAP, ROAD_HALF_WIDTH};

pub const TOTAL_LAPS: u32 = 2;
pub const TOTAL_CHECKPOINTS: u32 = (CHECKPOINTS_PER_LAP as u32) * TOTAL_LAPS;

#[derive(Clone, Debug)]
pub struct VehicleState {
    pub pos: Vec3,
    pub vel_xz: Vec2,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub steer_visual: f32,
    pub wheel_spin: f32,
    pub speed_ms: f32,
    pub slip_angle: f32,
    pub is_drifting: bool,
    pub is_boosting: bool,
    pub is_braking: bool,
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
    pub pad_cooldown: f32,
    pub run_started: bool,
    pub run_time_sec: f32,
    pub finished: bool,
    pub checkpoint_just_hit: bool,
    pub pad_just_hit: bool,
    pub road_up: Vec3,
}

impl VehicleState {
    pub fn spawn_at_start(track: &CyberCanyonTrack) -> Self {
        let start = track.samples[0];
        let yaw = start.forward.x.atan2(start.forward.z);
        Self {
            pos: start.pos + start.up * 0.10,
            vel_xz: Vec2::ZERO,
            yaw,
            pitch: 0.0,
            roll: 0.0,
            steer_visual: 0.0,
            wheel_spin: 0.0,
            speed_ms: 0.0,
            slip_angle: 0.0,
            is_drifting: false,
            is_boosting: false,
            is_braking: false,
            nitro: 55.0, // Launch with half a tank so players can feel Nitro immediately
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
            pad_cooldown: 0.0,
            run_started: false,
            run_time_sec: 0.0,
            finished: false,
            checkpoint_just_hit: false,
            pad_just_hit: false,
            road_up: start.up,
        }
    }

    #[inline]
    pub fn forward_xz(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }

    /// Screen-right horizontal vector matching `forward.cross(Vec3::Y)`.
    #[inline]
    pub fn right_xz(&self) -> Vec2 {
        Vec2::new(-self.yaw.cos(), self.yaw.sin())
    }

    #[inline]
    pub fn speed_kmh(&self) -> f32 {
        self.speed_ms * 3.6
    }

    #[inline]
    pub fn display_score(&self) -> u32 {
        (self.total_score + self.unbanked_drift_score).round().max(0.0) as u32
    }

    /// World model matrix for the vehicle chassis (+Z forward, +Y up, -X screen-right).
    pub fn chassis_matrix(&self) -> Mat4 {
        let rot_y = Quat::from_rotation_y(self.yaw);
        let rot_local = Quat::from_euler(glam::EulerRot::YXZ, 0.0, self.pitch, self.roll);
        Mat4::from_rotation_translation(rot_y * rot_local, self.pos)
    }

    /// Advances arcade-sim drift physics by one fixed deterministic step `dt` (1/60 s).
    pub fn step(&mut self, track: &CyberCanyonTrack, input: &InputState, dt: f32) {
        self.checkpoint_just_hit = false;
        self.pad_just_hit = false;
        self.shake_impulse = (self.shake_impulse - dt * 4.5).max(0.0);
        self.pad_cooldown = (self.pad_cooldown - dt).max(0.0);

        if self.finished {
            // Smooth coast-down across finish line
            self.vel_xz *= (1.0 - dt * 1.8).max(0.0);
            self.speed_ms = self.vel_xz.length();
            let fwd_v = self.vel_xz.dot(self.forward_xz());
            self.pos.x += self.vel_xz.x * dt;
            self.pos.z += self.vel_xz.y * dt;
            let proj = track.project_point(self.pos, self.track_seg_hint);
            self.track_seg_hint = proj.seg_idx;
            self.pos.y = proj.road_pos.y + 0.10;
            self.wheel_spin += fwd_v * dt / 0.38;
            return;
        }

        let raw_steer = input.steer(); // -1.0 Left, +1.0 Right
        let raw_throttle = input.throttle(); // +1.0 Forward, -1.0 Brake/Reverse
        let want_drift = input.is_down(InputState::KEY_DRIFT);
        let want_boost = input.is_down(InputState::KEY_BOOST);

        // Hold race clock & ghost rival at 00:00.0 until the pilot hits the gas!
        if !self.run_started {
            if raw_throttle.abs() > 0.05 || want_boost || want_drift {
                self.run_started = true;
            } else {
                return;
            }
        }

        self.run_time_sec += dt;

        // Smooth visual steering for front wheels & camera lead
        self.steer_visual += (raw_steer - self.steer_visual) * (dt * 12.0).min(1.0);

        let fwd = self.forward_xz();
        let right = self.right_xz();

        let mut v_fwd = self.vel_xz.dot(fwd);
        let v_lat = self.vel_xz.dot(right);
        let speed = self.vel_xz.length();

        // Nitro Overdrive activation
        self.is_boosting = want_boost && self.nitro > 1.5 && raw_throttle >= -0.1;
        if self.is_boosting {
            self.nitro = (self.nitro - dt * 27.0).max(0.0);
        } else {
            // Gentle passive trickle recovery
            self.nitro = (self.nitro + dt * 2.2).min(100.0);
        }

        // Longitudinal acceleration, braking & aerodynamic drag
        // Natural top speed ~74 m/s (266 km/h); Nitro peak ~97 m/s (349 km/h)
        let max_speed = if self.is_boosting { 97.0 } else { 74.5 };
        self.is_braking = raw_throttle < -0.1 && v_fwd > 4.0;

        if raw_throttle > 0.05 {
            let low_end_torque = if speed < 28.0 { 1.45 } else { 1.0 };
            let boost_accel = if self.is_boosting { 34.0 } else { 0.0 };
            let accel = (34.0 * low_end_torque + boost_accel) * raw_throttle;
            v_fwd += accel * dt;
        } else if raw_throttle < -0.05 {
            if v_fwd > 2.5 {
                v_fwd += raw_throttle * 58.0 * dt; // Strong carbon-ceramic brakes
            } else {
                v_fwd = (v_fwd + raw_throttle * 20.0 * dt).max(-18.0);
            }
        } else {
            // Natural engine coast drag
            v_fwd *= (1.0 - dt * 0.42).max(0.0);
        }

        // Quadratic aerodynamic drag capping speed smoothly
        let drag = 0.00052 * v_fwd * v_fwd.abs();
        v_fwd -= drag * dt;
        if v_fwd > max_speed {
            v_fwd += (max_speed - v_fwd) * (dt * 3.5).min(1.0);
        }

        // Drift engagement: either holding Space above 24 m/s (86 km/h) with steer,
        // or sustaining an active high-slip slide.
        let slip = v_lat.atan2(v_fwd.abs().max(1.0));
        let drifting_now = (want_drift && speed > 22.0 && (raw_steer.abs() > 0.08 || slip.abs() > 0.14))
            || (self.is_drifting && speed > 20.0 && slip.abs() > 0.16 && raw_throttle >= -0.2);
        self.is_drifting = drifting_now;

        // Steering yaw rate: responsive at all speeds, extra rotational authority during drift
        let speed_turn_scale = (speed / 12.0).clamp(0.0, 1.0);
        let dir_sign = if v_fwd >= -0.5 { 1.0 } else { -1.0 };
        let base_turn = if drifting_now { 2.15 } else { 1.55 };
        // Remember: screen-right is negative yaw delta in right-handed +Z forward coords!
        let yaw_delta = -raw_steer * base_turn * speed_turn_scale * dir_sign * dt;
        self.yaw += yaw_delta;

        // Recompute local components after yaw rotation so velocity preserves world momentum
        let new_fwd = self.forward_xz();
        let new_right = self.right_xz();
        let mut world_v = fwd * v_fwd + right * v_lat;
        let mut new_vf = world_v.dot(new_fwd);
        let mut new_vl = world_v.dot(new_right);

        // Lateral tire grip: tight grip when straight, silky controlled slide during drift!
        let lateral_grip = if drifting_now { 2.35 } else { 8.8 };
        new_vl *= (-lateral_grip * dt).exp();

        // Subtle drift propulsion & slip-angle assist keeps sweeping canyon drifts flowing
        if drifting_now {
            let drift_kick = -raw_steer * 4.2 * dt;
            new_vl += drift_kick;
            new_vf = (new_vf + 5.5 * dt).min(max_speed);
        }

        world_v = new_fwd * new_vf + new_right * new_vl;
        self.vel_xz = world_v;
        self.speed_ms = self.vel_xz.length();
        self.slip_angle = new_vl.atan2(new_vf.abs().max(2.0)).clamp(-0.95, 0.95);

        // Advance world position
        self.pos.x += self.vel_xz.x * dt;
        self.pos.z += self.vel_xz.y * dt;

        // Project onto Cyber-Canyon spline for elevation, banking & barrier containment
        let proj = track.project_point(self.pos, self.track_seg_hint);
        self.track_seg_hint = proj.seg_idx;
        self.track_s_meters = proj.s_meters;
        self.road_up = self.road_up.lerp(proj.up, (dt * 10.0).min(1.0)).normalize();

        let max_lat = ROAD_HALF_WIDTH - 1.35;
        let mut hit_wall = false;
        let mut clamped_lat = proj.lateral;
        if proj.lateral.abs() > max_lat {
            hit_wall = true;
            clamped_lat = proj.lateral.signum() * max_lat;

            // Project velocity tangentially along road forward + gentle inward bounce
            let track_fwd_xz = Vec2::new(proj.forward.x, proj.forward.z).normalize_or_zero();
            let track_right_xz = Vec2::new(proj.right.x, proj.right.z).normalize_or_zero();
            let along_v = self.vel_xz.dot(track_fwd_xz);
            let out_v = self.vel_xz.dot(track_right_xz);

            // Only penalize hard outward impact
            if out_v * proj.lateral.signum() > 4.0 {
                self.wall_hits += 1;
                self.shake_impulse = (self.shake_impulse + 0.55).min(1.0);
                // Hard wall scrape breaks unbanked drift chain
                self.unbanked_drift_score *= 0.25;
                self.drift_multiplier = 1.0;
                self.drift_chain_timer = 0.0;
            }

            let damp_fwd = along_v * 0.91;
            let inward_push = -proj.lateral.signum() * 3.8;
            self.vel_xz = track_fwd_xz * damp_fwd + track_right_xz * inward_push;
            self.speed_ms = self.vel_xz.length();

            // Gently align yaw slightly back toward track forward so player never sticks
            let track_yaw = proj.forward.x.atan2(proj.forward.z);
            let angle_err = wrap_angle(track_yaw - self.yaw);
            self.yaw += angle_err * (dt * 5.0).min(0.45);
        }

        let snapped = proj.road_pos + proj.right * clamped_lat + proj.up * 0.12;
        self.pos = Vec3::new(
            if hit_wall { snapped.x } else { self.pos.x },
            snapped.y,
            if hit_wall { snapped.z } else { self.pos.z },
        );

        // Visual pitch (road slope + brake dive / nitro squat) & roll (banking + drift lean)
        let road_pitch = (-proj.forward.y).clamp(-0.35, 0.35);
        let accel_pitch = if self.is_boosting {
            -0.045
        } else if self.is_braking {
            0.055
        } else {
            0.0
        };
        let target_pitch = road_pitch + accel_pitch;
        let target_roll = proj.bank_rad + self.slip_angle * 0.22 + self.steer_visual * 0.05;
        self.pitch += (target_pitch - self.pitch) * (dt * 10.0).min(1.0);
        self.roll += (target_roll - self.roll) * (dt * 10.0).min(1.0);
        self.wheel_spin += new_vf * dt / 0.38;

        // Drift Combo Scoring & Nitro Generation
        let abs_slip = self.slip_angle.abs();
        if abs_slip > 0.16 && self.speed_ms > 24.0 && !hit_wall {
            self.drift_chain_timer += dt;
            self.drift_multiplier = (1.0 + (self.drift_chain_timer * 0.55)).min(4.0);
            let rate = self.speed_kmh() * abs_slip * 1.45 * self.drift_multiplier;
            self.unbanked_drift_score += rate * dt;
            self.nitro = (self.nitro + dt * (11.0 + abs_slip * 14.0)).min(100.0);
        } else if self.unbanked_drift_score > 0.0 {
            // Bank cleanly completed drift chain into permanent total score!
            self.total_score += self.unbanked_drift_score;
            self.unbanked_drift_score = 0.0;
            self.drift_multiplier = 1.0;
            self.drift_chain_timer = 0.0;
        }

        // Passive speed points reward aggressive corner exit speed
        if self.speed_ms > 32.0 {
            self.total_score += (self.speed_ms - 32.0) * dt * 1.6;
        }

        // Check Apex Speed Boost Pads
        if self.pad_cooldown <= 0.0 {
            for pad in &track.boost_pads {
                if self.pos.distance_squared(pad.pos) < 18.0 {
                    self.pad_cooldown = 1.4;
                    self.pad_just_hit = true;
                    self.nitro = (self.nitro + 24.0).min(100.0);
                    let surge_dir = Vec2::new(self.yaw.sin(), self.yaw.cos());
                    self.vel_xz += surge_dir * 16.0;
                    self.speed_ms = self.vel_xz.length();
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
                // Crossed Start/Finish arch!
                if self.checkpoints_cleared >= TOTAL_CHECKPOINTS {
                    // Bank any active drift + award speed/clean-run finish bonus!
                    self.total_score += self.unbanked_drift_score;
                    self.unbanked_drift_score = 0.0;
                    let par_time = 78.0_f32;
                    let time_bonus = ((par_time - self.run_time_sec).max(0.0) * 420.0).min(18_000.0);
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

fn wrap_angle(mut a: f32) -> f32 {
    while a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    while a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_is_smooth_closed_and_has_realistic_lap_length() {
        let track = CyberCanyonTrack::build();
        assert!(track.total_length_m > 1200.0 && track.total_length_m < 2800.0);
        let first = track.samples[0].pos;
        let last = track.samples[track.samples.len() - 1].pos;
        assert!(first.distance(last) < 12.0, "Closed loop gap too wide");
    }

    #[test]
    fn vehicle_accelerates_drifts_and_stays_within_canyon_barriers() {
        let track = CyberCanyonTrack::build();
        let mut car = VehicleState::spawn_at_start(&track);
        let mut input = InputState::default();
        input.set_key_code("KeyW", true);

        // Accelerate 2.5 seconds straight
        for _ in 0..150 {
            car.step(&track, &input, 1.0 / 60.0);
        }
        assert!(car.speed_kmh() > 140.0, "Expected rapid launch speed, got {}", car.speed_kmh());

        // Initiate drift right for 1.5 seconds
        input.set_key_code("KeyD", true);
        input.set_key_code("Space", true);
        let mut saw_drift = false;
        for _ in 0..90 {
            car.step(&track, &input, 1.0 / 60.0);
            if car.is_drifting && car.slip_angle.abs() > 0.14 {
                saw_drift = true;
            }
            let proj = track.project_point(car.pos, car.track_seg_hint);
            assert!(
                proj.lateral.abs() <= ROAD_HALF_WIDTH,
                "Car clipped outside canyon barrier: lateral={}",
                proj.lateral
            );
        }
        assert!(saw_drift, "Expected drift state & slip angle to engage");
    }
}
