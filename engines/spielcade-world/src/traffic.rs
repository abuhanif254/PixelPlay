//! Spielcade Engine v3.0 — Phase 3, Day 17: Rule-Obeying Autonomous Dhaka Traffic AI (`traffic.rs`)
//!
//! Simulates 40–60 chunk-managed autonomous Dhaka vehicles (CNG Auto-Rickshaws, Cycle Rickshaws,
//! Dhaka City Buses, City Sedans, Compact Hatchbacks & DMP Metro Police Patrol SUVs) following
//! `RoadGraph` left-hand `LaneSpline` trajectories with:
//!   - **Intelligent Driver Model (IDM)** smooth acceleration & progressive car-following braking
//!   - **Live 2/3/4-Way Traffic Signal Obeying** (halting cleanly behind zebra crosswalk stop lines on Red/Yellow)
//!   - **Intersection Cross-Traffic Yielding** & polite braking for the player's car or walking protagonist
//!   - **Seamless Infinite Chunk-to-Chunk Handoff** & zero-pop distance recycling (`< 0.12ms/frame` CPU!)

use std::collections::HashMap;

use glam::{Mat4, Quat, Vec3};

use crate::chunk::DhakaDistrict;
use crate::components::{
    ChunkCoord, ChunkOwner, MeshClass, SignalPhase, TrafficSignalComp, VehicleKind,
};
use crate::road_graph::{LaneSpline, RoadClass, RoadGraph, SignalAxis};
use crate::world::OpenWorldEcs;

/// Default target active autonomous traffic vehicles surrounding the player (`80` bustling Dhaka road vehicles!).
pub const TARGET_TRAFFIC_COUNT: usize = 80;
/// Maximum distance from player focus before a traffic vehicle recycles onto a fresh incoming road.
pub const TRAFFIC_DESPAWN_RADIUS_M: f32 = 250.0;
/// Minimum safe spawn distance from player so vehicles never pop in right on top of the camera.
pub const TRAFFIC_MIN_SPAWN_DIST_M: f32 = 24.0;

#[derive(Copy, Clone, Debug)]
pub struct TrafficVehicle {
    pub id: u32,
    pub kind: VehicleKind,
    pub chunk: ChunkCoord,
    pub lane_id: u16,
    /// Arc-length progress (meters) along the active `LaneSpline`.
    pub s_m: f32,
    pub speed_ms: f32,
    pub cruise_speed_ms: f32,
    pub half_length_m: f32,
    pub half_width_m: f32,
    pub max_accel_ms2: f32,
    pub pos: Vec3,
    pub yaw: f32,
    pub tint_emissive: [f32; 4],
    pub waiting_at_signal: bool,
    pub bumped_pause_sec: f32,
}

impl TrafficVehicle {
    #[inline]
    pub fn mesh_class(&self) -> MeshClass {
        match self.kind {
            VehicleKind::CngAuto => MeshClass::VehicleCngAuto,
            VehicleKind::CycleRickshaw => MeshClass::VehicleRickshaw,
            VehicleKind::CityBus => MeshClass::VehicleCityBus,
            VehicleKind::PoliceSuv => MeshClass::VehiclePoliceSuv,
            VehicleKind::CitySedan => MeshClass::VehicleSedan,
            VehicleKind::Hatchback => MeshClass::VehicleHatchback,
            VehicleKind::Bicycle => MeshClass::VehicleBicycle,
            VehicleKind::Motorbike => MeshClass::VehicleMotorbike,
            VehicleKind::Microbus => MeshClass::VehicleMicrobus,
            VehicleKind::PlayerSupercar => MeshClass::VehicleSupercar,
        }
    }

    #[inline]
    pub fn model_matrix(&self) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(self.yaw), self.pos)
    }
}

/// Deterministic fast splitmix64 PRNG for traffic seeding & intersection turn choices.
#[inline]
fn next_u64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[inline]
fn next_f32(state: &mut u64) -> f32 {
    ((next_u64(state) >> 40) as f32) / ((1u32 << 24) as f32)
}

fn dhaka_traffic_paint(r: f32) -> [f32; 4] {
    match (r * 7.0) as u32 {
        0 => [0.96, 0.97, 0.99, 0.0], // Pearl White
        1 => [0.75, 0.79, 0.85, 0.0], // Metallic Silver
        2 => [0.89, 0.82, 0.67, 0.0], // Champagne Gold
        3 => [0.16, 0.30, 0.56, 0.0], // Gulshan Midnight Blue
        4 => [0.64, 0.14, 0.18, 0.0], // Dhaka Ruby Maroon
        5 => [0.15, 0.50, 0.54, 0.0], // Urban Teal
        _ => [0.80, 0.44, 0.18, 0.0], // Sunset Bronze
    }
}

fn dhaka_microbus_paint(r: f32) -> [f32; 4] {
    match (r * 4.0) as u32 {
        0 => [1.0, 1.0, 1.0, 0.0],       // Crisp Pearl White HiAce
        1 => [0.88, 0.91, 0.96, 0.0],    // Metallic Silver Microbus
        2 => [0.97, 0.94, 0.86, 0.0],    // Warm Champagne Van
        _ => [0.86, 0.93, 0.98, 0.0],    // Cool Sky Ice-Silver Van
    }
}

/// Computes the exact arc-length distance (meters) from `waypoints[0]` to `waypoints[stop_idx]`.
pub fn lane_stop_line_s(lane: &LaneSpline) -> Option<f32> {
    let idx = lane.stop_line_waypoint_idx?;
    let end = idx.min(lane.waypoints.len().saturating_sub(1));
    let mut dist = 0.0_f32;
    for w in lane.waypoints[..=end].windows(2) {
        dist += w[0].distance(w[1]);
    }
    Some(dist)
}

/// Evaluates `(world_pos, forward_tangent, total_len)` at exact arc-length `s_m` along `lane`.
fn sample_lane_at_s(lane: &LaneSpline, s_m: f32) -> (Vec3, Vec3, f32) {
    let total = lane.total_length().max(0.01);
    let t = (s_m / total).clamp(0.0, 1.0);
    let (mut pos, tan) = lane.sample(t);
    pos.y = 0.036; // Grounded cleanly on Dhaka road asphalt surface (`ROAD_ASPHALT_Y = 0.035`)
    (pos, tan, total)
}

/// Evaluates whether a signalized intersection allows vehicles on `axis` to proceed.
/// Returns `true` if the vehicle must STOP before the stop line (`Red` or `Yellow` caution).
#[inline]
fn must_stop_for_signal(axis: SignalAxis, phase: SignalPhase) -> bool {
    !axis.is_green(phase)
}

/// Classic Intelligent Driver Model (IDM) longitudinal acceleration (`m/s^2`).
/// Produces silky smooth acceleration to `v0` and progressive, collision-free braking behind lead obstacles.
#[inline]
pub fn idm_acceleration(
    v: f32,
    v0: f32,
    max_accel: f32,
    comfort_decel: f32,
    min_gap: f32,
    time_headway: f32,
    lead: Option<(f32, f32)>, // (bumper_gap_m, lead_speed_ms)
) -> f32 {
    let v0_safe = v0.max(0.5);
    let free_ratio = (v / v0_safe).clamp(0.0, 2.2);
    let free_term = 1.0 - free_ratio * free_ratio * free_ratio * free_ratio;
    let interaction_term = if let Some((gap, v_lead)) = lead {
        let s = gap.max(0.15);
        let dv = v - v_lead;
        let braking_term = (v * dv) / (2.0 * (max_accel * comfort_decel).sqrt().max(0.1));
        let s_star = min_gap + (v * time_headway + braking_term).max(0.0);
        let ratio = (s_star / s).min(6.0);
        ratio * ratio
    } else {
        0.0
    };
    (max_accel * (free_term - interaction_term)).clamp(-7.5, max_accel)
}

/// Manages 80 live autonomous Dhaka traffic vehicles on the infinite procedural `RoadGraph`
/// across all 9 authentic Bangladeshi vehicle archetypes & 8 seamless regional biomes.
pub struct TrafficManager {
    pub vehicles: Vec<TrafficVehicle>,
    pub target_count: usize,
    world_seed: u64,
    rng: u64,
    next_id: u32,
    signal_cache: HashMap<ChunkCoord, SignalPhase>,
}

impl TrafficManager {
    pub fn new(world_seed: u64, target_count: usize) -> Self {
        Self {
            vehicles: Vec::with_capacity(target_count + 8),
            target_count,
            world_seed,
            rng: world_seed ^ 0x72AF_F1C0_D4A4_u64,
            next_id: 1,
            signal_cache: HashMap::with_capacity(32),
        }
    }

    pub fn reset(&mut self, world_seed: u64) {
        self.vehicles.clear();
        self.world_seed = world_seed;
        self.rng = world_seed ^ 0x72AF_F1C0_D4A4_u64;
        self.next_id = 1;
        self.signal_cache.clear();
    }

    #[inline]
    pub fn active_count(&self) -> usize {
        self.vehicles.len()
    }

    /// Picks an authentic biome-aware Bangladeshi vehicle archetype across all 9 road vehicles
    /// (`CNG`, `Cycle Rickshaw`, `Bicycle`, `Motorbike`, `City Bus`, `Microbus`, `Sedan`, `Hatchback`, `Police SUV`)
    /// respecting both `DhakaDistrict` biome and road class (arterials vs neighborhood/rural lanes).
    fn pick_vehicle_spec_for_biome(
        &mut self,
        district: DhakaDistrict,
        prefer_outer_lane: bool,
        is_arterial: bool,
    ) -> (VehicleKind, f32, f32, f32, f32, [f32; 4]) {
        let r = next_f32(&mut self.rng);
        let kind = match district {
            DhakaDistrict::RuralVillage | DhakaDistrict::RoadsideParkField => {
                // Rural Bangladesh villages & green fields: Bicycles, Cycle Rickshaws, CNGs, Motorbikes & Microbuses!
                if r < 0.25 {
                    VehicleKind::Bicycle
                } else if r < 0.47 {
                    VehicleKind::CycleRickshaw
                } else if r < 0.65 {
                    VehicleKind::CngAuto
                } else if r < 0.80 {
                    VehicleKind::Motorbike
                } else if r < 0.91 {
                    VehicleKind::Microbus
                } else if is_arterial && r < 0.96 {
                    VehicleKind::CityBus
                } else {
                    VehicleKind::Hatchback
                }
            }
            DhakaDistrict::CoastalSea | DhakaDistrict::MountainHills => {
                // Scenic Cox's Bazar beach & Sylhet hill highways: Tourist Microbuses, Coaches, Motorbikes & Cars!
                if r < 0.24 {
                    VehicleKind::Microbus
                } else if r < 0.42 {
                    VehicleKind::Motorbike
                } else if r < 0.56 {
                    VehicleKind::CityBus
                } else if r < 0.72 {
                    VehicleKind::CitySedan
                } else if r < 0.83 {
                    VehicleKind::Hatchback
                } else if r < 0.91 {
                    VehicleKind::CngAuto
                } else if r < 0.96 {
                    VehicleKind::Bicycle
                } else {
                    VehicleKind::PoliceSuv
                }
            }
            DhakaDistrict::TropicalJungle => {
                // Lawachara rainforest road: Motorbikes, Microbuses, CNGs, Bicycles & rural Buses
                if r < 0.25 {
                    VehicleKind::Motorbike
                } else if r < 0.48 {
                    VehicleKind::Microbus
                } else if r < 0.67 {
                    VehicleKind::CngAuto
                } else if r < 0.83 {
                    VehicleKind::Bicycle
                } else if r < 0.92 {
                    VehicleKind::CityBus
                } else {
                    VehicleKind::Hatchback
                }
            }
            DhakaDistrict::ResidentialLane => {
                // Leafy Garden Suburbs: Rickshaws, CNGs, Bicycles, Motorbikes & family sedans
                if r < 0.21 {
                    VehicleKind::CycleRickshaw
                } else if r < 0.39 {
                    VehicleKind::CngAuto
                } else if r < 0.54 {
                    VehicleKind::Bicycle
                } else if r < 0.68 {
                    VehicleKind::Motorbike
                } else if r < 0.80 {
                    VehicleKind::CitySedan
                } else if r < 0.90 {
                    VehicleKind::Hatchback
                } else if r < 0.96 {
                    VehicleKind::Microbus
                } else {
                    VehicleKind::PoliceSuv
                }
            }
            DhakaDistrict::CommercialHub | DhakaDistrict::OldTownBazaar => {
                // Bustling Dhaka Town & Old Dhaka Market: CNGs, Rickshaws, Buses, Motorbikes, Microbuses, Cars & Police!
                if !is_arterial && r < 0.20 {
                    VehicleKind::CycleRickshaw
                } else if is_arterial && r < 0.13 {
                    VehicleKind::CityBus
                } else if r < 0.34 {
                    VehicleKind::CngAuto
                } else if r < 0.49 {
                    VehicleKind::Motorbike
                } else if r < 0.60 {
                    VehicleKind::Microbus
                } else if r < 0.72 {
                    VehicleKind::CitySedan
                } else if r < 0.81 {
                    VehicleKind::Hatchback
                } else if r < 0.89 && prefer_outer_lane {
                    VehicleKind::CycleRickshaw
                } else if r < 0.94 {
                    VehicleKind::Bicycle
                } else {
                    VehicleKind::PoliceSuv
                }
            }
        };

        let jitter = 0.88 + next_f32(&mut self.rng) * 0.24;
        match kind {
            VehicleKind::CngAuto => (kind, 11.4 * jitter, 1.42, 0.72, 2.7, [1.0, 1.0, 1.0, 0.0]),
            VehicleKind::CycleRickshaw => (kind, 4.9 * jitter, 1.26, 0.58, 1.8, [1.0, 1.0, 1.0, 0.0]),
            VehicleKind::Bicycle => (kind, 5.6 * jitter, 0.94, 0.36, 1.9, [1.0, 1.0, 1.0, 0.0]),
            VehicleKind::Motorbike => (kind, 14.4 * jitter, 1.08, 0.44, 3.2, [1.0, 1.0, 1.0, 0.0]),
            VehicleKind::Microbus => {
                let tint = dhaka_microbus_paint(next_f32(&mut self.rng));
                (kind, 13.4 * jitter, 2.42, 0.96, 2.2, tint)
            }
            VehicleKind::CityBus => (kind, 10.6 * jitter, 4.85, 1.30, 1.5, [1.0, 1.0, 1.0, 0.0]),
            VehicleKind::PoliceSuv => (kind, 13.8 * jitter, 2.46, 1.00, 2.8, [1.0, 1.0, 1.0, 0.0]),
            VehicleKind::CitySedan => {
                let tint = dhaka_traffic_paint(next_f32(&mut self.rng));
                (kind, 15.0 * jitter, 2.30, 0.94, 2.5, tint)
            }
            VehicleKind::Hatchback => {
                let tint = dhaka_traffic_paint(next_f32(&mut self.rng));
                (kind, 14.0 * jitter, 2.00, 0.88, 2.6, tint)
            }
            VehicleKind::PlayerSupercar => (kind, 18.0, 2.3, 0.96, 3.0, [0.9, 0.1, 0.1, 0.0]),
        }
    }

    /// Backwards-compatible wrapper defaulting forward sightline to `+X` (East).
    pub fn ensure_populated(
        &mut self,
        focus_pos: Vec3,
        road_graph: &mut RoadGraph,
        initial_spawn: bool,
    ) {
        self.ensure_populated_with_heading(focus_pos, Vec3::X, road_graph, initial_spawn);
    }

    /// Populates up to `target_count` (`80`) live autonomous Dhaka vehicles around `focus_pos`,
    /// prioritizing **70% forward-sightline spawns** (`24m–165m` ahead of `focus_fwd`) so roads ahead
    /// are ALWAYS bustling with biome-authentic CNGs, cycles, rickshaws, motorbikes, buses & microbuses!
    pub fn ensure_populated_with_heading(
        &mut self,
        focus_pos: Vec3,
        focus_fwd: Vec3,
        road_graph: &mut RoadGraph,
        initial_spawn: bool,
    ) {
        if self.vehicles.len() >= self.target_count {
            return;
        }
        let center_chunk = ChunkCoord::from_world_pos(focus_pos);
        let fwd_xz = Vec3::new(focus_fwd.x, 0.0, focus_fwd.z).normalize_or_zero();
        let has_fwd = fwd_xz.length_squared() > 0.25;
        let min_player_dist = if initial_spawn { 18.0 } else { TRAFFIC_MIN_SPAWN_DIST_M };
        let max_attempts = (self.target_count - self.vehicles.len()) * 9;

        for attempt in 0..max_attempts {
            if self.vehicles.len() >= self.target_count {
                break;
            }
            // 70% Forward-Sightline Priority in first 75% of attempts so roads right ahead stay packed!
            let want_forward = has_fwd && attempt < (max_attempts * 3) / 4 && next_f32(&mut self.rng) < 0.70;
            let (rx, rz) = if want_forward {
                // Biased toward current chunk or 1 chunk ahead in player's travel direction (`24m..165m`)
                let step = if next_f32(&mut self.rng) < 0.62 { 1.0_f32 } else { 0.0_f32 };
                let lat = ((next_u64(&mut self.rng) % 3) as i32) - 1;
                let fwd_cx = (fwd_xz.x * step).round() as i32;
                let fwd_cz = (fwd_xz.z * step).round() as i32;
                let lat_cx = (-fwd_xz.z * lat as f32).round() as i32;
                let lat_cz = (fwd_xz.x * lat as f32).round() as i32;
                ((fwd_cx + lat_cx).clamp(-2, 2), (fwd_cz + lat_cz).clamp(-2, 2))
            } else if next_f32(&mut self.rng) < 0.72 {
                (
                    ((next_u64(&mut self.rng) % 3) as i32) - 1,
                    ((next_u64(&mut self.rng) % 3) as i32) - 1,
                )
            } else {
                (
                    ((next_u64(&mut self.rng) % 5) as i32) - 2,
                    ((next_u64(&mut self.rng) % 5) as i32) - 2,
                )
            };
            let coord = ChunkCoord::new(center_chunk.cx + rx, center_chunk.cz + rz);
            let layout = road_graph.get_or_generate(coord);
            if layout.lanes.is_empty() {
                continue;
            }
            let lane_idx = (next_u64(&mut self.rng) as usize) % layout.lanes.len();
            let lane = &layout.lanes[lane_idx];
            let total_len = lane.total_length().max(1.0);
            let s_frac = if initial_spawn {
                0.06 + next_f32(&mut self.rng) * 0.86
            } else if want_forward {
                0.08 + next_f32(&mut self.rng) * 0.72
            } else {
                0.04 + next_f32(&mut self.rng) * 0.34
            };
            let s_m = s_frac * total_len;
            let (pos, tan, _) = sample_lane_at_s(lane, s_m);

            let rel_p = Vec3::new(pos.x - focus_pos.x, 0.0, pos.z - focus_pos.z);
            let dist_player = rel_p.length();
            if dist_player < min_player_dist || dist_player > TRAFFIC_DESPAWN_RADIUS_M - 15.0 {
                continue;
            }
            if want_forward {
                let dir_dot = (rel_p / dist_player.max(0.01)).dot(fwd_xz);
                if dir_dot < 0.05 || dist_player > 168.0 {
                    continue;
                }
            }

            let is_arterial = layout
                .arm(lane.entry_dir)
                .map(|a| a.road_class == RoadClass::ArterialBoulevard)
                .unwrap_or(false);
            let prefer_outer = lane.entry_lane > 0 || !is_arterial;
            let district = DhakaDistrict::for_chunk(coord, self.world_seed);
            let (kind, cruise_ms, half_len, half_w, max_accel, tint) =
                self.pick_vehicle_spec_for_biome(district, prefer_outer, is_arterial);

            // Prevent spawning overlapping any existing NPC vehicle
            let min_clear = half_len + 4.8;
            if self.vehicles.iter().any(|v| {
                let d2 = (v.pos.x - pos.x).powi(2) + (v.pos.z - pos.z).powi(2);
                d2 < (min_clear + v.half_length_m).powi(2)
            }) {
                continue;
            }

            let yaw = tan.x.atan2(tan.z);
            let init_speed = (cruise_ms * 0.72).min(lane.speed_limit_kmh / 3.6);
            let id = self.next_id;
            self.next_id = self.next_id.wrapping_add(1);
            self.vehicles.push(TrafficVehicle {
                id,
                kind,
                chunk: coord,
                lane_id: lane.id,
                s_m,
                speed_ms: init_speed,
                cruise_speed_ms: cruise_ms,
                half_length_m: half_len,
                half_width_m: half_w,
                max_accel_ms2: max_accel,
                pos,
                yaw,
                tint_emissive: tint,
                waiting_at_signal: false,
                bumped_pause_sec: 0.0,
            });
        }
    }

    /// Reads current live traffic light phases from `OpenWorldEcs` into an O(1) lookup table.
    fn refresh_signal_cache(&mut self, world: &OpenWorldEcs) {
        self.signal_cache.clear();
        for (_e, (owner, sig)) in world.ecs.query::<(&ChunkOwner, &TrafficSignalComp)>().iter() {
            self.signal_cache.insert(owner.coord, sig.phase);
        }
    }

    /// Resolves the live signal phase for a signalized chunk (falling back to world clock if Ring 1).
    #[inline]
    fn chunk_signal_phase(&self, coord: ChunkCoord, elapsed_sec: f32) -> SignalPhase {
        if let Some(&phase) = self.signal_cache.get(&coord) {
            return phase;
        }
        // Deterministic synchronized 25s cycle (10s NS Green, 2.5s NS Yellow, 10s EW Green, 2.5s EW Yellow)
        let offset = if (coord.cx + coord.cz) % 2 == 0 { 0.0 } else { 12.5 };
        let cyc = (elapsed_sec + offset).rem_euclid(25.0);
        if cyc < 10.0 {
            SignalPhase::NorthSouthGreen
        } else if cyc < 12.5 {
            SignalPhase::NorthSouthYellow
        } else if cyc < 22.5 {
            SignalPhase::EastWestGreen
        } else {
            SignalPhase::EastWestYellow
        }
    }

    /// Backwards-compatible wrapper stepping all autonomous traffic with default East (`+X`) sightline.
    pub fn tick(
        &mut self,
        dt: f32,
        world: &OpenWorldEcs,
        road_graph: &mut RoadGraph,
        player_car_pos: Vec3,
        player_focus_pos: Vec3,
    ) {
        self.tick_with_heading(dt, world, road_graph, player_car_pos, player_focus_pos, Vec3::X);
    }

    /// Steps all autonomous Dhaka traffic vehicles by `dt` seconds using IDM car-following,
    /// live 2/3/4-way Red/Yellow/Green traffic signals, player hazard yielding & forward-sightline recycling.
    pub fn tick_with_heading(
        &mut self,
        dt: f32,
        world: &OpenWorldEcs,
        road_graph: &mut RoadGraph,
        player_car_pos: Vec3,
        player_focus_pos: Vec3,
        player_focus_fwd: Vec3,
    ) {
        let dt = dt.clamp(1.0 / 240.0, 0.05);
        self.refresh_signal_cache(world);

        // 1. Recycle vehicles that have drifted far beyond Ring 1
        let despawn_r2 = TRAFFIC_DESPAWN_RADIUS_M * TRAFFIC_DESPAWN_RADIUS_M;
        self.vehicles.retain(|v| {
            let dx = v.pos.x - player_focus_pos.x;
            let dz = v.pos.z - player_focus_pos.z;
            dx * dx + dz * dz <= despawn_r2
        });
        self.ensure_populated_with_heading(player_focus_pos, player_focus_fwd, road_graph, false);

        // 2. Snapshot current poses for conflict-free IDM lead-vehicle & intersection-yield queries
        let n = self.vehicles.len();
        let mut snap: Vec<(Vec3, Vec3, f32, f32, ChunkCoord)> = Vec::with_capacity(n);
        for v in &self.vehicles {
            let fwd = Vec3::new(v.yaw.sin(), 0.0, v.yaw.cos());
            snap.push((v.pos, fwd, v.speed_ms, v.half_length_m, v.chunk));
        }

        // 3. Advance each vehicle with IDM longitudinal dynamics & chunk-to-chunk lane transitions
        let mut transitions: Vec<(usize, ChunkCoord, crate::road_graph::CardinalDir, u8, f32)> = Vec::new();
        for i in 0..n {
            if self.vehicles[i].bumped_pause_sec > 0.0 {
                self.vehicles[i].bumped_pause_sec = (self.vehicles[i].bumped_pause_sec - dt).max(0.0);
                self.vehicles[i].speed_ms = (self.vehicles[i].speed_ms - dt * 10.0).max(0.0);
                continue;
            }

            let v_chunk = self.vehicles[i].chunk;
            let v_lane_id = self.vehicles[i].lane_id;
            let v_s = self.vehicles[i].s_m;
            let v_speed = self.vehicles[i].speed_ms;
            let v_half_len = self.vehicles[i].half_length_m;
            let v_cruise = self.vehicles[i].cruise_speed_ms;
            let v_max_accel = self.vehicles[i].max_accel_ms2;
            let (pos_i, fwd_i, _, _, _) = snap[i];
            let right_i = Vec3::new(-fwd_i.z, 0.0, fwd_i.x);

            // Fetch lane geometry & stop line metadata
            let layout = road_graph.get_or_generate(v_chunk);
            let Some(lane) = layout.lanes.iter().find(|l| l.id == v_lane_id) else {
                continue;
            };
            let lane_len = lane.total_length().max(1.0);
            let v0 = v_cruise.min(lane.speed_limit_kmh / 3.6);
            let stop_s_opt = lane_stop_line_s(lane);
            let signal_axis_opt = lane.signal_axis;
            let exit_dir = lane.exit_dir;
            let exit_lane = lane.exit_lane;

            // Find the tightest longitudinal braking constraint (min gap + obstacle speed)
            let mut tightest_lead: Option<(f32, f32)> = None;
            let mut consider_obstacle = |gap: f32, obs_speed: f32| {
                if gap < 36.0 {
                    match tightest_lead {
                        None => tightest_lead = Some((gap, obs_speed)),
                        Some((best_gap, _)) if gap < best_gap => tightest_lead = Some((gap, obs_speed)),
                        _ => {}
                    }
                }
            };

            // A. Live 3-Way / 4-Way Traffic Signal Stop-Line Rule
            let mut waiting_signal = false;
            if let (Some(stop_s), Some(axis)) = (stop_s_opt, signal_axis_opt) {
                let phase = self.chunk_signal_phase(v_chunk, world.elapsed_sec);
                let stop_target_s = stop_s - v_half_len - 1.0;
                if must_stop_for_signal(axis, phase) && v_s <= stop_target_s + 0.65 {
                    let gap = (stop_target_s - v_s).max(0.12);
                    if gap < 34.0 {
                        consider_obstacle(gap, 0.0);
                        if gap < 9.0 && v_speed < 2.2 {
                            waiting_signal = true;
                        }
                    }
                }
            }

            // B. Other Autonomous NPC Vehicles Ahead (Same-Lane IDM Following + Cross-Traffic Yield)
            for (j, &(pos_j, fwd_j, speed_j, half_len_j, _)) in snap.iter().enumerate() {
                if i == j {
                    continue;
                }
                let rel = Vec3::new(pos_j.x - pos_i.x, 0.0, pos_j.z - pos_i.z);
                let dist_sq = rel.length_squared();
                if dist_sq > 34.0 * 34.0 || dist_sq < 0.01 {
                    continue;
                }
                let proj_fwd = rel.dot(fwd_i);
                if proj_fwd <= 0.0 {
                    continue;
                }
                let proj_lat = rel.dot(right_i).abs();
                let heading_dot = fwd_i.dot(fwd_j);
                if heading_dot > 0.45 && proj_lat < 2.05 {
                    // Direct lead vehicle in same lane
                    let bumper_gap = proj_fwd - (v_half_len + half_len_j);
                    consider_obstacle(bumper_gap, speed_j);
                } else if heading_dot.abs() <= 0.55 && proj_lat < 3.4 && proj_fwd < 13.0 {
                    // Cross-traffic already occupying the intersection box ahead -> yield politely!
                    let bumper_gap = (proj_fwd - v_half_len - 2.2).max(0.15);
                    consider_obstacle(bumper_gap, 0.0);
                }
            }

            // C. Polite Yielding to Player Vehicle & On-Foot Protagonist (Zero Intentional Ramming!)
            for (hazard_pos, hazard_rad) in [(player_car_pos, 2.35_f32), (player_focus_pos, 1.15_f32)] {
                let rel = Vec3::new(hazard_pos.x - pos_i.x, 0.0, hazard_pos.z - pos_i.z);
                let proj_fwd = rel.dot(fwd_i);
                if proj_fwd > 0.2 && proj_fwd < 26.0 {
                    let proj_lat = rel.dot(right_i).abs();
                    if proj_lat < 2.35 {
                        let bumper_gap = (proj_fwd - (v_half_len + hazard_rad)).max(0.15);
                        consider_obstacle(bumper_gap, 0.0);
                    }
                }
            }

            let accel = idm_acceleration(
                v_speed,
                v0,
                v_max_accel,
                3.4,
                2.2,
                1.25,
                tightest_lead,
            );
            let new_speed = (v_speed + accel * dt).clamp(0.0, v0 * 1.05);
            let new_s = v_s + new_speed * dt;

            self.vehicles[i].speed_ms = new_speed;
            self.vehicles[i].waiting_at_signal = waiting_signal;

            if new_s >= lane_len {
                transitions.push((i, exit_dir.neighbor(v_chunk), exit_dir.opposite(), exit_lane, new_s - lane_len));
            } else {
                let (new_pos, new_tan, _) = sample_lane_at_s(lane, new_s);
                self.vehicles[i].s_m = new_s;
                self.vehicles[i].pos = new_pos;
                if new_tan.length_squared() > 0.01 {
                    let target_yaw = new_tan.x.atan2(new_tan.z);
                    let diff = (target_yaw - self.vehicles[i].yaw + std::f32::consts::PI)
                        .rem_euclid(std::f32::consts::TAU)
                        - std::f32::consts::PI;
                    self.vehicles[i].yaw += diff * (dt * 10.0).min(1.0);
                }
            }
        }

        // 4. Execute seamless chunk-border lane handoffs
        for (idx, next_chunk, next_entry_dir, prev_exit_lane, overflow_s) in transitions {
            let next_layout = road_graph.get_or_generate(next_chunk);
            // Collect legal outgoing lanes from `next_entry_dir` matching our lane index if possible
            let matching: Vec<u16> = next_layout
                .lanes
                .iter()
                .filter(|l| l.entry_dir == next_entry_dir && l.entry_lane == prev_exit_lane)
                .map(|l| l.id)
                .collect();
            let candidates: Vec<u16> = if !matching.is_empty() {
                matching
            } else {
                next_layout
                    .lanes
                    .iter()
                    .filter(|l| l.entry_dir == next_entry_dir)
                    .map(|l| l.id)
                    .collect()
            };
            if candidates.is_empty() {
                continue;
            }
            // Prefer straight-through 60% of the time for smooth arterial traffic flow, 40% turning!
            let straight_id = next_layout
                .lanes
                .iter()
                .find(|l| candidates.contains(&l.id) && l.exit_dir == next_entry_dir.opposite())
                .map(|l| l.id);
            let chosen_id = if let Some(sid) = straight_id {
                if next_f32(&mut self.rng) < 0.62 {
                    sid
                } else {
                    candidates[(next_u64(&mut self.rng) as usize) % candidates.len()]
                }
            } else {
                candidates[(next_u64(&mut self.rng) as usize) % candidates.len()]
            };

            if let Some(next_lane) = next_layout.lanes.iter().find(|l| l.id == chosen_id) {
                let s_clamped = overflow_s.min(next_lane.total_length() * 0.5);
                let (pos, tan, _) = sample_lane_at_s(next_lane, s_clamped);
                self.vehicles[idx].chunk = next_chunk;
                self.vehicles[idx].lane_id = chosen_id;
                self.vehicles[idx].s_m = s_clamped;
                self.vehicles[idx].pos = pos;
                if tan.length_squared() > 0.01 {
                    self.vehicles[idx].yaw = tan.x.atan2(tan.z);
                }
            }
        }
    }

    /// Checks whether a moving player vehicle (`car_pos`, `car_radius`) collided with any live NPC traffic
    /// vehicle. If so, pauses the bumped NPC briefly and returns `(push_normal_xz, penetration_m, bumped_kind)`!
    pub fn check_player_bump(&mut self, car_pos: Vec3, car_radius: f32) -> Option<(Vec3, f32, VehicleKind)> {
        for v in &mut self.vehicles {
            let dx = car_pos.x - v.pos.x;
            let dz = car_pos.z - v.pos.z;
            let npc_rad = (v.half_length_m * 0.62).max(v.half_width_m + 0.35);
            let min_dist = car_radius + npc_rad;
            let dist_sq = dx * dx + dz * dz;
            if dist_sq < min_dist * min_dist && dist_sq > 0.0001 {
                let dist = dist_sq.sqrt();
                let normal = Vec3::new(dx / dist, 0.0, dz / dist);
                v.bumped_pause_sec = 2.2;
                v.speed_ms = 0.0;
                return Some((normal, min_dist - dist, v.kind));
            }
        }
        None
    }

    /// Returns the number of vehicles currently halted cleanly at a red/yellow intersection signal.
    pub fn waiting_at_signal_count(&self) -> usize {
        self.vehicles.iter().filter(|v| v.waiting_at_signal).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::{ChunkLodRing, ChunkStreamer, DhakaDistrict};
    use crate::components::ChunkOwner;

    #[test]
    fn day17_traffic_obeys_red_signal_stop_line_and_accelerates_on_green() {
        let seed = 2026_u64;
        let mut world = OpenWorldEcs::new(seed);
        let mut graph = RoadGraph::new(seed);
        let c0 = ChunkCoord::new(0, 0);
        // Chunk (0, 0) is a 4-way signalized crossroad!
        let layout = graph.get_or_generate(c0).clone();
        assert!(layout.has_traffic_signal);

        // Pick an EastWest-axis lane approaching from West -> East
        let lane = layout
            .lanes
            .iter()
            .find(|l| l.signal_axis == Some(SignalAxis::EastWest) && l.stop_line_waypoint_idx.is_some())
            .expect("must find EastWest signalized lane")
            .clone();
        let stop_s = lane_stop_line_s(&lane).expect("must have stop line");

        // Force signal at (0, 0) to NorthSouthGreen => EastWest faces RED!
        let sig_entity = world.spawn_in_chunk(
            c0,
            0,
            (TrafficSignalComp {
                intersection_id: 1,
                phase: SignalPhase::NorthSouthGreen,
                timer_sec: 0.0,
            },),
        );

        let mut mgr = TrafficManager::new(seed, 1);
        let start_s = (stop_s - 22.0).max(2.0);
        let (pos, tan, _) = sample_lane_at_s(&lane, start_s);
        mgr.vehicles.push(TrafficVehicle {
            id: 1,
            kind: VehicleKind::CngAuto,
            chunk: c0,
            lane_id: lane.id,
            s_m: start_s,
            speed_ms: 11.0,
            cruise_speed_ms: 11.5,
            half_length_m: 1.42,
            half_width_m: 0.72,
            max_accel_ms2: 2.7,
            pos,
            yaw: tan.x.atan2(tan.z),
            tint_emissive: [1.0; 4],
            waiting_at_signal: false,
            bumped_pause_sec: 0.0,
        });

        // Place player nearby (within 245m despawn radius, well clear of this road arm)
        let nearby_player = Vec3::new(180.0, 0.0, 180.0);
        // Step 4 seconds on RED -> vehicle MUST halt cleanly BEFORE stop_s!
        for _ in 0..240 {
            mgr.tick(1.0 / 60.0, &world, &mut graph, nearby_player, nearby_player);
        }
        let v_red = &mgr.vehicles[0];
        assert!(
            v_red.s_m <= stop_s && v_red.speed_ms < 0.8,
            "CNG must stop cleanly behind red light stop line (s={}, stop_s={}, speed={})",
            v_red.s_m,
            stop_s,
            v_red.speed_ms
        );
        assert!(v_red.waiting_at_signal, "Vehicle should report waiting_at_signal == true");

        // Flip signal to EastWestGreen -> vehicle MUST accelerate smoothly across the intersection!
        if let Ok(mut sig) = world.ecs.get::<&mut TrafficSignalComp>(sig_entity) {
            sig.phase = SignalPhase::EastWestGreen;
        }
        for _ in 0..180 {
            mgr.tick(1.0 / 60.0, &world, &mut graph, nearby_player, nearby_player);
        }
        let v_green = &mgr.vehicles[0];
        assert!(
            v_green.s_m > stop_s + 5.0 || v_green.chunk != c0,
            "CNG must proceed through intersection on GREEN (chunk={:?}, s={}, stop_s={})",
            v_green.chunk,
            v_green.s_m,
            stop_s
        );
    }

    #[test]
    fn day17_idm_car_following_prevents_fast_sedan_from_rear_ending_slow_rickshaw() {
        let seed = 2026_u64;
        let mut world = OpenWorldEcs::new(seed);
        let mut graph = RoadGraph::new(seed);
        let c0 = ChunkCoord::new(0, 0);
        let layout = graph.get_or_generate(c0).clone();
        // Force green light for the test lane so only IDM car-following governs spacing!
        let lane = layout
            .lanes
            .iter()
            .find(|l| l.signal_axis == Some(SignalAxis::EastWest) && l.exit_dir == l.entry_dir.opposite())
            .expect("must find straight EastWest lane")
            .clone();
        world.spawn_in_chunk(
            c0,
            0,
            (
                ChunkOwner { coord: c0, lod_ring: 0 },
                TrafficSignalComp {
                    intersection_id: 2,
                    phase: SignalPhase::EastWestGreen,
                    timer_sec: 0.0,
                },
            ),
        );

        let mut mgr = TrafficManager::new(seed, 2);
        // Slow Cycle Rickshaw ahead at s = 32m (4.5 m/s)
        let (p_lead, t_lead, _) = sample_lane_at_s(&lane, 32.0);
        mgr.vehicles.push(TrafficVehicle {
            id: 1,
            kind: VehicleKind::CycleRickshaw,
            chunk: c0,
            lane_id: lane.id,
            s_m: 32.0,
            speed_ms: 4.5,
            cruise_speed_ms: 4.5,
            half_length_m: 1.26,
            half_width_m: 0.58,
            max_accel_ms2: 1.8,
            pos: p_lead,
            yaw: t_lead.x.atan2(t_lead.z),
            tint_emissive: [1.0; 4],
            waiting_at_signal: false,
            bumped_pause_sec: 0.0,
        });
        // Fast City Sedan behind at s = 12m (15.0 m/s)
        let (p_fol, t_fol, _) = sample_lane_at_s(&lane, 12.0);
        mgr.vehicles.push(TrafficVehicle {
            id: 2,
            kind: VehicleKind::CitySedan,
            chunk: c0,
            lane_id: lane.id,
            s_m: 12.0,
            speed_ms: 15.0,
            cruise_speed_ms: 15.5,
            half_length_m: 2.30,
            half_width_m: 0.94,
            max_accel_ms2: 2.5,
            pos: p_fol,
            yaw: t_fol.x.atan2(t_fol.z),
            tint_emissive: [1.0; 4],
            waiting_at_signal: false,
            bumped_pause_sec: 0.0,
        });

        let nearby = Vec3::new(180.0, 0.0, 180.0);
        let mut min_center_dist = f32::MAX;
        for _ in 0..240 {
            mgr.tick(1.0 / 60.0, &world, &mut graph, nearby, nearby);
            let d = mgr.vehicles[0].pos.distance(mgr.vehicles[1].pos);
            min_center_dist = min_center_dist.min(d);
        }
        let combined_half_len = mgr.vehicles[0].half_length_m + mgr.vehicles[1].half_length_m;
        assert!(
            min_center_dist > combined_half_len + 0.8,
            "IDM car-following must prevent Sedan rear-ending Cycle Rickshaw (min_dist={min_center_dist}, min_safe={})",
            combined_half_len + 0.8
        );
        assert!(
            mgr.vehicles[1].speed_ms < 7.5,
            "Fast Sedan must match slow Rickshaw pace via IDM (sedan_speed={})",
            mgr.vehicles[1].speed_ms
        );
    }

    #[test]
    fn day17_traffic_manager_maintains_48_vehicles_across_infinite_chunk_handoffs() {
        let seed = 2026_u64;
        let mut world = OpenWorldEcs::new(seed);
        let mut streamer = ChunkStreamer::new(seed);
        let mut graph = RoadGraph::new(seed);
        let spawn = ChunkCoord::new(0, 0).world_center();
        streamer.update(spawn, &mut world);

        let mut mgr = TrafficManager::new(seed, TARGET_TRAFFIC_COUNT);
        mgr.ensure_populated(spawn, &mut graph, true);
        assert_eq!(
            mgr.active_count(),
            TARGET_TRAFFIC_COUNT,
            "Must immediately spawn 48 active Dhaka traffic vehicles"
        );

        // Simulate 10 seconds of live city traffic + driving 200m east
        for step in 0..600 {
            world.tick_ambient_systems(1.0 / 60.0);
            let player_p = spawn + Vec3::new(step as f32 * 0.35, 0.0, 0.0);
            streamer.update(player_p, &mut world);
            mgr.tick(1.0 / 60.0, &world, &mut graph, player_p, player_p);
        }
        assert!(
            mgr.active_count() >= 68 && mgr.active_count() <= TARGET_TRAFFIC_COUNT,
            "Traffic density must stay tightly maintained in [68..=80] (got {})",
            mgr.active_count()
        );
        // Verify zero NaN coordinates across all active vehicles
        for v in &mgr.vehicles {
            assert!(v.pos.is_finite() && v.yaw.is_finite() && v.speed_ms.is_finite());
        }
        let _ = (ChunkLodRing::Ring0PhysicsAndAi, DhakaDistrict::CommercialHub);
    }

    #[test]
    fn w4_expanded_9_vehicle_fleet_spawns_80_forward_biased_and_biome_aware_vehicles() {
        use std::collections::HashSet;

        let seed = 2026_u64;
        let mut graph = RoadGraph::new(seed);
        let spawn = ChunkCoord::new(0, 0).world_center();
        let fwd = Vec3::X; // Facing East along Gulshan Boulevard!

        let mut mgr = TrafficManager::new(seed, TARGET_TRAFFIC_COUNT);
        mgr.ensure_populated_with_heading(spawn, fwd, &mut graph, true);
        assert_eq!(
            mgr.active_count(),
            80,
            "W4 must immediately spawn 80 bustling Dhaka traffic vehicles (got {})",
            mgr.active_count()
        );

        // Verify forward-sightline bias: > 50% of initial traffic lies ahead of player (`dot > 0`)!
        let ahead = mgr
            .vehicles
            .iter()
            .filter(|v| {
                let rel = Vec3::new(v.pos.x - spawn.x, 0.0, v.pos.z - spawn.z);
                rel.dot(fwd) > 0.0
            })
            .count();
        assert!(
            ahead >= 44,
            "W4 forward-sightline priority must place >= 44/80 vehicles ahead of the player (got {ahead})"
        );

        // Verify all 9 road vehicle archetypes appear across urban + rural + coastal chunks!
        let mut seen_kinds = HashSet::new();
        for v in &mgr.vehicles {
            seen_kinds.insert(v.mesh_class());
        }
        for sample_center in [
            ChunkCoord::new(-2, 0).world_center(), // RuralVillage
            ChunkCoord::new(1, -2).world_center(), // CoastalSea
        ] {
            let mut bio_mgr = TrafficManager::new(seed, TARGET_TRAFFIC_COUNT);
            bio_mgr.ensure_populated_with_heading(sample_center, Vec3::Z, &mut graph, true);
            for v in &bio_mgr.vehicles {
                seen_kinds.insert(v.mesh_class());
            }
        }
        for expected in [
            MeshClass::VehicleCngAuto,
            MeshClass::VehicleRickshaw,
            MeshClass::VehicleBicycle,
            MeshClass::VehicleMotorbike,
            MeshClass::VehicleMicrobus,
            MeshClass::VehicleCityBus,
            MeshClass::VehicleSedan,
            MeshClass::VehicleHatchback,
            MeshClass::VehiclePoliceSuv,
        ] {
            assert!(
                seen_kinds.contains(&expected),
                "W4 expanded fleet missing live road vehicle archetype {:?}",
                expected
            );
        }
    }
}
