//! Live AI Grand-Tour Opponent Supercars (`ai_traffic.rs`)
//!
//! Simulates 6 real 3D exotic supercars (Pearl White, Lamborghini Giallo Gold, Porsche Cobalt
//! Sapphire, Aston British Racing Emerald, McLaren Papaya Orange, Liquid Titanium Silver)
//! cruising & racing around the 1.68 km scenic highway using GPU Hardware Instancing (zero
//! extra `.glb` download!), complete with spinning forged alloy wheels, realistic lane-weaving,
//! elastic vehicle-to-vehicle bumper collisions, and high-speed Clean Overtake bonuses!

use glam::{Mat4, Quat, Vec3};
use spielcade_engine::InstanceRaw;

use crate::track::{CyberCanyonTrack, ROAD_HALF_WIDTH, TRACK_SEGMENTS};

pub const AI_CAR_COUNT: usize = 6;

const WHEEL_OFFSETS: [Vec3; 4] = [
    Vec3::new(0.95, 0.39, 1.38),  // FL
    Vec3::new(-0.95, 0.39, 1.38), // FR
    Vec3::new(0.98, 0.39, -1.36), // RL
    Vec3::new(-0.98, 0.39, -1.36),// RR
];

pub struct AiTrafficCar {
    pub s_meters: f32,
    pub speed_ms: f32,
    pub base_speed_ms: f32,
    pub lane_offset: f32,
    pub target_lane: f32,
    pub paint_color: [f32; 4],
    pub spin_rad: f32,
    pub pos: Vec3,
    pub rot: Quat,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub overtake_cooldown: f32,
    pub bump_cooldown: f32,
    pub phase: f32,
}

pub struct TrafficInteraction {
    pub collision_impulse: Vec3,
    pub collision_point: Option<Vec3>,
    pub clean_overtakes: u32,
}

pub struct AiTrafficSystem {
    pub cars: Vec<AiTrafficCar>,
}

impl AiTrafficSystem {
    pub fn spawn(track: &CyberCanyonTrack) -> Self {
        let len = track.total_length_m;
        // 6 distinct exotic showroom paint liveries spaced dynamically ahead along the highway
        let specs: [(f32, f32, f32, [f32; 4]); AI_CAR_COUNT] = [
            // 1. Glacier Pearl White cruising right lane ahead of start line
            (0.055, 39.5, 3.8, [0.92, 0.94, 0.98, 0.0]),
            // 2. Lamborghini Giallo Gold sweeping fast left apex line
            (0.165, 51.0, -3.5, [0.98, 0.72, 0.05, 0.0]),
            // 3. Porsche Cobalt Sapphire mid-pace grand tourer
            (0.320, 45.5, 3.4, [0.06, 0.30, 0.92, 0.0]),
            // 4. Aston British Racing Emerald scenic cruiser
            (0.510, 38.0, -3.9, [0.04, 0.40, 0.18, 0.0]),
            // 5. McLaren Papaya Sunset Orange fast pace rival
            (0.690, 54.5, 3.1, [0.98, 0.34, 0.03, 0.0]),
            // 6. Liquid Titanium Silver right-lane grand tourer
            (0.845, 43.0, -3.3, [0.68, 0.72, 0.78, 0.0]),
        ];

        let mut cars = Vec::with_capacity(AI_CAR_COUNT);
        for (idx, &(frac, speed_ms, lane, color)) in specs.iter().enumerate() {
            let s = frac * len;
            let mut car = AiTrafficCar {
                s_meters: s,
                speed_ms,
                base_speed_ms: speed_ms,
                lane_offset: lane,
                target_lane: lane,
                paint_color: color,
                spin_rad: 0.0,
                pos: Vec3::ZERO,
                rot: Quat::IDENTITY,
                forward: Vec3::Z,
                right: Vec3::X,
                up: Vec3::Y,
                overtake_cooldown: 0.0,
                bump_cooldown: 0.0,
                phase: (idx as f32) * 1.37,
            };
            Self::sync_pose(&mut car, track);
            cars.push(car);
        }

        Self { cars }
    }

    pub fn reset(&mut self, track: &CyberCanyonTrack) {
        *self = Self::spawn(track);
    }

    fn sync_pose(car: &mut AiTrafficCar, track: &CyberCanyonTrack) {
        let total = track.total_length_m.max(1.0);
        let s_wrap = car.s_meters.rem_euclid(total);
        let f_seg = (s_wrap / total) * (TRACK_SEGMENTS as f32);
        let idx0 = (f_seg.floor() as usize) % TRACK_SEGMENTS;
        let idx1 = (idx0 + 1) % TRACK_SEGMENTS;
        let frac = f_seg - f_seg.floor();

        let a = track.samples[idx0];
        let b = track.samples[idx1];
        let road_pos = a.pos.lerp(b.pos, frac);
        let fwd = a.forward.lerp(b.forward, frac).normalize_or_zero();
        let right = a.right.lerp(b.right, frac).normalize_or_zero();
        let up = a.up.lerp(b.up, frac).normalize_or_zero();

        // Slight road crown height matching road mesh
        let u_norm = (car.lane_offset / ROAD_HALF_WIDTH).clamp(-1.0, 1.0);
        let crown = (1.0 - u_norm * u_norm) * 0.08;
        car.pos = road_pos + right * car.lane_offset + up * (crown + 0.04);
        car.forward = fwd;
        car.right = right;
        car.up = up;

        // Right-handed Spielcade basis: +X = left = up x fwd, +Y = up, +Z = forward
        let basis_x = up.cross(fwd).normalize_or_zero();
        let rot_mat = Mat4::from_cols(
            basis_x.extend(0.0),
            up.extend(0.0),
            fwd.extend(0.0),
            Vec3::ZERO.extend(1.0),
        );
        car.rot = Quat::from_mat4(&rot_mat);
    }

    pub fn step(
        &mut self,
        track: &CyberCanyonTrack,
        player_pos: Vec3,
        player_speed_ms: f32,
        player_mass_kg: f32,
        elapsed_sec: f32,
        dt: f32,
    ) -> TrafficInteraction {
        let mut interaction = TrafficInteraction {
            collision_impulse: Vec3::ZERO,
            collision_point: None,
            clean_overtakes: 0,
        };

        let total = track.total_length_m.max(1.0);
        for car in &mut self.cars {
            car.overtake_cooldown = (car.overtake_cooldown - dt).max(0.0);
            car.bump_cooldown = (car.bump_cooldown - dt).max(0.0);

            // Smooth organic scenic lane weaving & subtle corner deceleration
            let wave = (elapsed_sec * 0.24 + car.phase).sin() * 1.15;
            let desired_lane = (car.target_lane + wave).clamp(-(ROAD_HALF_WIDTH - 3.2), ROAD_HALF_WIDTH - 3.2);
            car.lane_offset += (desired_lane - car.lane_offset) * (dt * 1.4).min(1.0);

            // Ease speed gently into sharp corners so AI supercars look natural and authentic
            let seg_idx = (((car.s_meters.rem_euclid(total)) / total) * (TRACK_SEGMENTS as f32)) as usize % TRACK_SEGMENTS;
            let curv = track.samples[seg_idx].curvature.abs();
            let corner_speed = car.base_speed_ms * (1.0 - (curv * 14.0).clamp(0.0, 0.34));
            car.speed_ms += (corner_speed - car.speed_ms) * (dt * 2.5).min(1.0);
            car.s_meters = (car.s_meters + car.speed_ms * dt).rem_euclid(total);
            car.spin_rad += (car.speed_ms / 0.39) * dt;

            Self::sync_pose(car, track);

            // Evaluate realistic vehicle-to-vehicle bumper physics & clean overtake detection
            let delta = player_pos - car.pos;
            let d2 = delta.length_squared();
            if d2 < 36.0 {
                let rel_fwd = delta.dot(car.forward);
                let rel_right = delta.dot(car.right);
                let rel_up = delta.dot(car.up);

                // Realistic supercar bounding-box collision check (2.15m width x 4.55m length)
                if rel_right.abs() < 2.15 && rel_fwd.abs() < 4.55 && rel_up.abs() < 1.8 {
                    if car.bump_cooldown <= 0.0 {
                        car.bump_cooldown = 0.22;
                        let push_lat = if rel_right >= 0.0 { 1.0 } else { -1.0 };
                        let push_dir = (car.right * push_lat * 0.82
                            + car.forward * if rel_fwd >= 0.0 { 0.45 } else { -0.55 })
                            .normalize_or_zero();
                        let rel_v = (player_speed_ms - car.speed_ms).abs().clamp(5.0, 32.0);
                        interaction.collision_impulse += push_dir * (player_mass_kg * (4.2 + rel_v * 0.32));
                        interaction.collision_point = Some((player_pos + car.pos) * 0.5 + car.up * 0.65);

                        // AI car reacts visibly to bump (slides gently away from impact!)
                        car.lane_offset = (car.lane_offset - push_lat * 1.1)
                            .clamp(-(ROAD_HALF_WIDTH - 2.6), ROAD_HALF_WIDTH - 2.6);
                        car.speed_ms *= 0.88;
                    }
                } else if car.overtake_cooldown <= 0.0
                    && player_speed_ms > 32.0
                    && rel_fwd > 2.0
                    && rel_fwd < 5.5
                    && rel_right.abs() < 5.2
                {
                    // Clean high-speed near-miss overtake bonus!
                    car.overtake_cooldown = 8.0;
                    interaction.clean_overtakes += 1;
                }
            }
        }

        interaction
    }

    pub fn build_body_instances(
        &self,
    ) -> (
        Vec<InstanceRaw>, // Chassis (painted per car!)
        Vec<InstanceRaw>, // Canopy glass
        Vec<InstanceRaw>, // Carbon aero
        Vec<InstanceRaw>, // Headlights (Xenon white HDR)
        Vec<InstanceRaw>, // Taillights (Crimson LED HDR)
        Vec<InstanceRaw>, // 24 Tires
        Vec<InstanceRaw>, // 24 Forged Alloy Rims
    ) {
        let mut chassis = Vec::with_capacity(self.cars.len());
        let mut canopy = Vec::with_capacity(self.cars.len());
        let mut carbon = Vec::with_capacity(self.cars.len());
        let mut heads = Vec::with_capacity(self.cars.len());
        let mut tails = Vec::with_capacity(self.cars.len());
        let mut tires = Vec::with_capacity(self.cars.len() * 4);
        let mut rims = Vec::with_capacity(self.cars.len() * 4);

        for car in &self.cars {
            let m = Mat4::from_rotation_translation(car.rot, car.pos);
            chassis.push(InstanceRaw::from_matrix(m, car.paint_color));
            canopy.push(InstanceRaw::from_matrix(m, [0.025, 0.035, 0.055, 0.0]));
            carbon.push(InstanceRaw::from_matrix(m, [1.0, 1.0, 1.0, 0.0]));
            heads.push(InstanceRaw::from_matrix(m, [0.96, 0.98, 1.0, 3.0]));
            tails.push(InstanceRaw::from_matrix(m, [1.0, 0.08, 0.16, 3.2]));

            for &w_off in &WHEEL_OFFSETS {
                let w_rot = if w_off.x < 0.0 {
                    Quat::from_rotation_y(std::f32::consts::PI) * Quat::from_rotation_x(-car.spin_rad)
                } else {
                    Quat::from_rotation_x(car.spin_rad)
                };
                let wm = m * Mat4::from_rotation_translation(w_rot, w_off);
                tires.push(InstanceRaw::from_matrix(wm, [0.025, 0.027, 0.032, 0.0]));
                rims.push(InstanceRaw::from_matrix(wm, [0.76, 0.80, 0.86, 0.0]));
            }
        }

        (chassis, canopy, carbon, heads, tails, tires, rims)
    }
}
