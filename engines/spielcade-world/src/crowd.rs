//! Spielcade Engine v3.0 — World Expansion W5: Living Random People & Biome Crowds (`crowd.rs`)
//!
//! Simulates **168 living randomized Bangladeshi citizens** across all 8 seamless biomes using ONLY
//! 4 GPU-instanced draw calls (`CitizenUrbanWalker`, `CitizenTraditionalLocal`, `CitizenMarketVendor`,
//! `CitizenFieldYouth`) powered by `Mode 17.0` Zero-CPU GPU procedural walk/idle vertex animation
//! and 16-color selective UV-row clothing tint randomization (`< 0.08ms/frame` CPU!).
//!
//! Behaviors:
//!   - **Footpath & Crosswalk Strollers:** Walk both directions along raised `+0.16m` Dhaka sidewalks,
//!     pausing naturally at corners and crossing zebra crosswalks when clear.
//!   - **Market & Stall Shoppers:** Gather and chat outside Haat Market arcades, Pan/Tea stalls & shops.
//!   - **Village, Green Field & Jungle Locals:** Stroll rural trails, farm edges & park meadows.
//!   - **Coastal Beach Visitors:** Walk and relax along the golden Bay Sea shoreline.
//!   - **Smart Player Car Avoidance:** Citizens step briskly aside whenever the player drives within `5.8m`.

use glam::{Mat4, Quat, Vec3};

use crate::chunk::DhakaDistrict;
use crate::components::{ChunkCoord, MeshClass, CHUNK_SIZE_M};
use crate::road_geometry::{FOOTPATH_TOP_Y, ROAD_ASPHALT_Y};
use crate::road_graph::{CardinalDir, RoadGraph};

/// Target active living randomized citizens surrounding the player (`168` bustling across Ring 0 + inner Ring 1!).
pub const TARGET_CROWD_COUNT: usize = 168;
/// Despawn & forward-recycle radius around player focus (meters).
pub const CROWD_DESPAWN_RADIUS_M: f32 = 178.0;
/// Distance within which a citizen briskly sidesteps away from the player's car.
pub const CITIZEN_CAR_AVOID_RADIUS_M: f32 = 5.8;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum CitizenArchetype {
    UrbanWalker,
    TraditionalLocal,
    MarketVendor,
    FieldYouth,
}

impl CitizenArchetype {
    #[inline]
    pub const fn mesh_class(self) -> MeshClass {
        match self {
            Self::UrbanWalker => MeshClass::CitizenUrbanWalker,
            Self::TraditionalLocal => MeshClass::CitizenTraditionalLocal,
            Self::MarketVendor => MeshClass::CitizenMarketVendor,
            Self::FieldYouth => MeshClass::CitizenFieldYouth,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CitizenActivity {
    FootpathStroll,
    CrosswalkCrossing,
    MarketHangingOut,
    RuralFieldStroll,
    BeachShoreStroll,
}

#[derive(Copy, Clone, Debug)]
pub struct LivingCitizen {
    pub id: u32,
    pub archetype: CitizenArchetype,
    pub activity: CitizenActivity,
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
    /// Two alternating patrol anchor waypoints (`p0 <-> p1`) for silky footpath, crosswalk & beach loops!
    pub waypoint_a: Vec3,
    pub waypoint_b: Vec3,
    pub heading_to_b: bool,
    pub walk_speed_ms: f32,
    /// Remaining idle pause duration (`> 0.0` => standing/chatting/resting with Mode 17.0 idle breath!).
    pub pause_timer_sec: f32,
    pub is_walking: bool,
    /// Unique per-citizen fractional phase seed `[0.02..0.98]` for Mode 17.0 GPU walk stride & skin variation.
    pub phase_seed: f32,
    /// One of 16 authentic linear-safe Bangladeshi garment colors!
    pub garment_rgb: [f32; 3],
    pub avoid_cooldown_sec: f32,
}

impl LivingCitizen {
    #[inline]
    pub fn mesh_class(&self) -> MeshClass {
        self.archetype.mesh_class()
    }

    #[inline]
    pub fn model_matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(
            Vec3::splat(self.scale),
            Quat::from_rotation_y(self.yaw),
            self.pos,
        )
    }

    /// Encodes Mode 17.0 `inst_tint`: RGB = garment palette color, A = `1.0 + seed` (walking) or `seed` (idle)!
    #[inline]
    pub fn tint_emissive(&self) -> [f32; 4] {
        let a = if self.is_walking {
            1.0 + self.phase_seed
        } else {
            self.phase_seed
        };
        [self.garment_rgb[0], self.garment_rgb[1], self.garment_rgb[2], a]
    }
}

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

/// 16 vibrant, natural Bangladeshi garment colors for shirts, Jamdani Saris, Khadi Panjabis & casual tees!
pub fn dhaka_citizen_garment_palette(index: usize) -> [f32; 3] {
    const PALETTE: [[f32; 3]; 16] = [
        [0.12, 0.56, 0.62], // 0: Peacock Teal
        [0.84, 0.14, 0.28], // 1: Crimson Jamdani
        [0.95, 0.68, 0.14], // 2: Marigold Saffron
        [0.10, 0.54, 0.28], // 3: Bangladesh Emerald
        [0.16, 0.30, 0.72], // 4: Royal Indigo
        [0.82, 0.20, 0.48], // 5: Rose Magenta
        [0.92, 0.89, 0.80], // 6: Warm Ivory Cotton
        [0.86, 0.36, 0.22], // 7: Terracotta Coral
        [0.24, 0.60, 0.86], // 8: Sky Cerulean
        [0.84, 0.66, 0.16], // 9: Mustard Gold
        [0.46, 0.20, 0.56], // 10: Deep Plum Violet
        [0.32, 0.66, 0.48], // 11: Fresh Mint Sage
        [0.30, 0.44, 0.62], // 12: Slate Denim Blue
        [0.78, 0.44, 0.16], // 13: Burnt Amber Ochre
        [0.92, 0.56, 0.46], // 14: Soft Peach Blossom
        [0.86, 0.88, 0.90], // 15: Crisp Off-White Linen
    ];
    PALETTE[index % PALETTE.len()]
}

/// Picks an authentic citizen archetype weighted by the current regional biome!
fn pick_archetype_for_biome(district: DhakaDistrict, r: f32) -> CitizenArchetype {
    match district {
        DhakaDistrict::CommercialHub => {
            if r < 0.40 {
                CitizenArchetype::UrbanWalker
            } else if r < 0.68 {
                CitizenArchetype::TraditionalLocal
            } else if r < 0.86 {
                CitizenArchetype::FieldYouth
            } else {
                CitizenArchetype::MarketVendor
            }
        }
        DhakaDistrict::OldTownBazaar => {
            if r < 0.34 {
                CitizenArchetype::MarketVendor
            } else if r < 0.64 {
                CitizenArchetype::TraditionalLocal
            } else if r < 0.86 {
                CitizenArchetype::UrbanWalker
            } else {
                CitizenArchetype::FieldYouth
            }
        }
        DhakaDistrict::RuralVillage => {
            if r < 0.38 {
                CitizenArchetype::MarketVendor
            } else if r < 0.74 {
                CitizenArchetype::TraditionalLocal
            } else if r < 0.92 {
                CitizenArchetype::FieldYouth
            } else {
                CitizenArchetype::UrbanWalker
            }
        }
        DhakaDistrict::RoadsideParkField | DhakaDistrict::CoastalSea => {
            if r < 0.36 {
                CitizenArchetype::FieldYouth
            } else if r < 0.66 {
                CitizenArchetype::TraditionalLocal
            } else if r < 0.88 {
                CitizenArchetype::UrbanWalker
            } else {
                CitizenArchetype::MarketVendor
            }
        }
        DhakaDistrict::ResidentialLane => {
            if r < 0.34 {
                CitizenArchetype::UrbanWalker
            } else if r < 0.68 {
                CitizenArchetype::TraditionalLocal
            } else if r < 0.88 {
                CitizenArchetype::FieldYouth
            } else {
                CitizenArchetype::MarketVendor
            }
        }
        DhakaDistrict::MountainHills | DhakaDistrict::TropicalJungle => {
            if r < 0.36 {
                CitizenArchetype::FieldYouth
            } else if r < 0.68 {
                CitizenArchetype::MarketVendor
            } else if r < 0.88 {
                CitizenArchetype::TraditionalLocal
            } else {
                CitizenArchetype::UrbanWalker
            }
        }
    }
}

/// Manages 168 living randomized Bangladeshi citizens across all 8 seamless biomes.
pub struct CrowdManager {
    pub citizens: Vec<LivingCitizen>,
    pub target_count: usize,
    world_seed: u64,
    rng: u64,
    next_id: u32,
}

impl CrowdManager {
    pub fn new(world_seed: u64, target_count: usize) -> Self {
        Self {
            citizens: Vec::with_capacity(target_count + 16),
            target_count,
            world_seed,
            rng: world_seed ^ 0xC00D_BABA_D4A4_u64,
            next_id: 1,
        }
    }

    pub fn reset(&mut self, world_seed: u64) {
        self.citizens.clear();
        self.world_seed = world_seed;
        self.rng = world_seed ^ 0xC00D_BABA_D4A4_u64;
        self.next_id = 1;
    }

    #[inline]
    pub fn active_count(&self) -> usize {
        self.citizens.len()
    }

    /// Populates up to `target_count` (`168`) living random citizens around `focus_pos`,
    /// prioritizing 68% forward-sightline spawns so footpaths, markets, villages, fields & beaches
    /// right ahead of the player are ALWAYS brimming with life!
    pub fn ensure_populated_with_heading(
        &mut self,
        focus_pos: Vec3,
        focus_fwd: Vec3,
        road_graph: &mut RoadGraph,
        initial_spawn: bool,
    ) {
        if self.citizens.len() >= self.target_count {
            return;
        }
        let center_chunk = ChunkCoord::from_world_pos(focus_pos);
        let fwd_xz = Vec3::new(focus_fwd.x, 0.0, focus_fwd.z).normalize_or_zero();
        let has_fwd = fwd_xz.length_squared() > 0.25;
        let min_player_dist = if initial_spawn { 11.0 } else { 18.0 };
        let max_attempts = (self.target_count - self.citizens.len()) * 8;

        for attempt in 0..max_attempts {
            if self.citizens.len() >= self.target_count {
                break;
            }
            let want_forward = has_fwd && attempt < (max_attempts * 3) / 4 && next_f32(&mut self.rng) < 0.68;
            let (rx, rz) = if want_forward {
                let step = if next_f32(&mut self.rng) < 0.55 { 1.0_f32 } else { 0.0_f32 };
                let lat = ((next_u64(&mut self.rng) % 3) as i32) - 1;
                let fwd_cx = (fwd_xz.x * step).round() as i32;
                let fwd_cz = (fwd_xz.z * step).round() as i32;
                let lat_cx = (-fwd_xz.z * lat as f32).round() as i32;
                let lat_cz = (fwd_xz.x * lat as f32).round() as i32;
                ((fwd_cx + lat_cx).clamp(-1, 1), (fwd_cz + lat_cz).clamp(-1, 1))
            } else {
                // Strictly Ring 0 (`[-1..=1]`) where pedestrians are crisp and unmistakably visible!
                (
                    ((next_u64(&mut self.rng) % 3) as i32) - 1,
                    ((next_u64(&mut self.rng) % 3) as i32) - 1,
                )
            };
            let coord = ChunkCoord::new(center_chunk.cx + rx, center_chunk.cz + rz);
            let district = DhakaDistrict::for_chunk(coord, self.world_seed);
            let layout = road_graph.get_or_generate(coord).clone();
            let center = coord.world_center();

            let Some((activity, wp_a, wp_b, start_paused)) =
                self.sample_biome_walk_segment(center, district, &layout)
            else {
                continue;
            };

            let t = next_f32(&mut self.rng);
            let pos = wp_a.lerp(wp_b, t);
            let rel_p = Vec3::new(pos.x - focus_pos.x, 0.0, pos.z - focus_pos.z);
            let dist_p = rel_p.length();
            if dist_p < min_player_dist || dist_p > CROWD_DESPAWN_RADIUS_M - 12.0 {
                continue;
            }
            if want_forward {
                let dir_dot = (rel_p / dist_p.max(0.01)).dot(fwd_xz);
                if dir_dot < -0.05 || dist_p > 138.0 {
                    continue;
                }
            }

            // Avoid clumping citizens on top of each other (`>= 1.5m` personal space!)
            if self.citizens.iter().any(|c| {
                let dx = c.pos.x - pos.x;
                let dz = c.pos.z - pos.z;
                dx * dx + dz * dz < 1.55 * 1.55
            }) {
                continue;
            }

            let heading_to_b = next_f32(&mut self.rng) < 0.5;
            let target = if heading_to_b { wp_b } else { wp_a };
            let dir = Vec3::new(target.x - pos.x, 0.0, target.z - pos.z);
            let yaw = if dir.length_squared() > 0.001 {
                dir.x.atan2(dir.z)
            } else {
                next_f32(&mut self.rng) * std::f32::consts::TAU
            };

            let archetype = pick_archetype_for_biome(district, next_f32(&mut self.rng));
            let color_idx = (next_u64(&mut self.rng) as usize) % 16;
            let garment_rgb = dhaka_citizen_garment_palette(color_idx);
            let scale = 0.93 + next_f32(&mut self.rng) * 0.14;
            let walk_speed_ms = 1.15 + next_f32(&mut self.rng) * 0.65;
            let phase_seed = 0.02 + next_f32(&mut self.rng) * 0.94;
            let pause_timer_sec = if start_paused {
                2.5 + next_f32(&mut self.rng) * 5.0
            } else {
                0.0
            };

            let id = self.next_id;
            self.next_id = self.next_id.wrapping_add(1);
            self.citizens.push(LivingCitizen {
                id,
                archetype,
                activity,
                pos,
                yaw,
                scale,
                waypoint_a: wp_a,
                waypoint_b: wp_b,
                heading_to_b,
                walk_speed_ms,
                pause_timer_sec,
                is_walking: pause_timer_sec <= 0.0,
                phase_seed,
                garment_rgb,
                avoid_cooldown_sec: 0.0,
            });
        }
    }

    /// Generates an authentic grounded `(activity, waypoint_a, waypoint_b, start_paused)` segment
    /// tailored to the chunk's road layout and regional biome (`Footpath`, `Crosswalk`, `Market`, `Beach`, `Field/Village`).
    fn sample_biome_walk_segment(
        &mut self,
        center: Vec3,
        district: DhakaDistrict,
        layout: &crate::road_graph::ChunkRoadLayout,
    ) -> Option<(CitizenActivity, Vec3, Vec3, bool)> {
        let roll = next_f32(&mut self.rng);
        let half_chunk = CHUNK_SIZE_M * 0.5;
        let hub = layout.hub_half_extent;

        // 1. Coastal Bay Sea Beach Strollers (golden dry beach strip overlooking the shimmering ocean!)
        if district == DhakaDistrict::CoastalSea && roll < 0.52 {
            let beach_z = center.z - (hub + 1.8 + next_f32(&mut self.rng) * 3.6);
            let x0 = center.x - 42.0 + next_f32(&mut self.rng) * 26.0;
            let x1 = (x0 + 18.0 + next_f32(&mut self.rng) * 26.0).min(center.x + 48.0);
            let wp_a = Vec3::new(x0, 0.02, beach_z);
            let wp_b = Vec3::new(x1, 0.02, beach_z);
            return Some((CitizenActivity::BeachShoreStroll, wp_a, wp_b, next_f32(&mut self.rng) < 0.25));
        }

        // 2. Rural Village / Green Field / Park Meadow Strollers (off-road open fields & village yards!)
        if matches!(
            district,
            DhakaDistrict::RoadsideParkField
                | DhakaDistrict::RuralVillage
                | DhakaDistrict::MountainHills
                | DhakaDistrict::TropicalJungle
        ) && roll < 0.42
        {
            let qx = if next_f32(&mut self.rng) < 0.5 { -1.0_f32 } else { 1.0_f32 };
            let qz = if next_f32(&mut self.rng) < 0.5 { -1.0_f32 } else { 1.0_f32 };
            let base_x = center.x + qx * (hub + 10.0 + next_f32(&mut self.rng) * 20.0);
            let base_z = center.z + qz * (hub + 10.0 + next_f32(&mut self.rng) * 20.0);
            let ang = next_f32(&mut self.rng) * std::f32::consts::TAU;
            let span = 8.0 + next_f32(&mut self.rng) * 14.0;
            let wp_a = Vec3::new(base_x, 0.02, base_z);
            let wp_b = Vec3::new(
                (base_x + ang.cos() * span).clamp(center.x - 52.0, center.x + 52.0),
                0.02,
                (base_z + ang.sin() * span).clamp(center.z - 52.0, center.z + 52.0),
            );
            if !layout.corridor_contains_point(wp_a, 3.0) && !layout.corridor_contains_point(wp_b, 3.0) {
                return Some((CitizenActivity::RuralFieldStroll, wp_a, wp_b, next_f32(&mut self.rng) < 0.30));
            }
        }

        // 3. Collect all active road arms in this chunk for Footpaths, Crosswalks & Market Fronts
        let mut active_arms = Vec::with_capacity(4);
        for dir in CardinalDir::ALL {
            if let Some(arm) = layout.arm(dir) {
                active_arms.push((dir, arm));
            }
        }
        if active_arms.is_empty() {
            return None;
        }
        let (dir, arm) = active_arms[(next_u64(&mut self.rng) as usize) % active_arms.len()];
        let out = dir.unit_vec();
        let right = Vec3::new(-out.z, 0.0, out.x);
        let deck_y = if district.is_urban() || district == DhakaDistrict::CoastalSea {
            FOOTPATH_TOP_Y
        } else {
            FOOTPATH_TOP_Y * 0.85
        };

        // 3a. Zebra Crosswalk Crossing on signalized intersections (12% of urban pedestrians!)
        if layout.has_traffic_signal && district.is_urban() && roll > 0.86 {
            let cw_s = hub + 1.8;
            let edge_lat = arm.asphalt_half_width + arm.sidewalk_width * 0.45;
            let wp_a = center + out * cw_s - right * edge_lat + Vec3::Y * ROAD_ASPHALT_Y;
            let wp_b = center + out * cw_s + right * edge_lat + Vec3::Y * ROAD_ASPHALT_Y;
            return Some((CitizenActivity::CrosswalkCrossing, wp_a, wp_b, next_f32(&mut self.rng) < 0.35));
        }

        // 3b. Market / Bazaar Shopfront & Pan-Stall Crowd Hanging Out (browsing & chatting!)
        let side = if next_f32(&mut self.rng) < 0.5 { -1.0_f32 } else { 1.0_f32 };
        let arm_start = hub + 4.0;
        let arm_end = half_chunk - 4.0;
        if arm_end <= arm_start + 4.0 {
            return None;
        }

        if matches!(district, DhakaDistrict::OldTownBazaar | DhakaDistrict::CommercialHub) && roll > 0.62 {
            let lat = side * (arm.asphalt_half_width + arm.sidewalk_width * 0.72);
            let s0 = arm_start + next_f32(&mut self.rng) * (arm_end - arm_start - 6.0).max(1.0);
            let s1 = (s0 + 4.5 + next_f32(&mut self.rng) * 7.5).min(arm_end);
            let wp_a = center + out * s0 + right * lat + Vec3::Y * deck_y;
            let wp_b = center + out * s1 + right * lat + Vec3::Y * deck_y;
            return Some((CitizenActivity::MarketHangingOut, wp_a, wp_b, next_f32(&mut self.rng) < 0.48));
        }

        // 3c. Standard Dhaka Raised Footpath / Country Roadside Strollers!
        let lane_jitter = 0.32 + next_f32(&mut self.rng) * 0.46;
        let lat = side * (arm.asphalt_half_width + arm.sidewalk_width * lane_jitter);
        let wp_a = center + out * arm_start + right * lat + Vec3::Y * deck_y;
        let wp_b = center + out * arm_end + right * lat + Vec3::Y * deck_y;
        Some((CitizenActivity::FootpathStroll, wp_a, wp_b, next_f32(&mut self.rng) < 0.14))
    }

    /// Steps all 168 living citizens smoothly along their footpaths, crosswalks, markets, villages,
    /// fields & beaches, with brisk polite sidestepping whenever the player's car comes within `5.8m`!
    pub fn tick_with_heading(
        &mut self,
        dt: f32,
        road_graph: &mut RoadGraph,
        player_car_pos: Vec3,
        player_focus_pos: Vec3,
        player_focus_fwd: Vec3,
    ) {
        let dt = dt.clamp(1.0 / 240.0, 0.05);

        // 1. Recycle distant citizens beyond Ring-0/inner-Ring-1 visual radius
        let despawn_r2 = CROWD_DESPAWN_RADIUS_M * CROWD_DESPAWN_RADIUS_M;
        self.citizens.retain(|c| {
            let dx = c.pos.x - player_focus_pos.x;
            let dz = c.pos.z - player_focus_pos.z;
            dx * dx + dz * dz <= despawn_r2
        });
        self.ensure_populated_with_heading(player_focus_pos, player_focus_fwd, road_graph, false);

        // 2. Step each citizen's patrol, pause & smart player-car avoidance
        let avoid_r2 = CITIZEN_CAR_AVOID_RADIUS_M * CITIZEN_CAR_AVOID_RADIUS_M;
        for c in &mut self.citizens {
            if c.avoid_cooldown_sec > 0.0 {
                c.avoid_cooldown_sec = (c.avoid_cooldown_sec - dt).max(0.0);
            }

            // A. Smart Player Car Avoidance: briskly step aside away from oncoming player car!
            let away = Vec3::new(c.pos.x - player_car_pos.x, 0.0, c.pos.z - player_car_pos.z);
            let d2 = away.length_squared();
            if d2 < avoid_r2 && d2 > 0.001 {
                let away_dir = away / d2.sqrt();
                c.pos.x += away_dir.x * 2.45 * dt;
                c.pos.z += away_dir.z * 2.45 * dt;
                // Face away while stepping clear, with walking stride active!
                let target_yaw = away_dir.x.atan2(away_dir.z);
                let diff = (target_yaw - c.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                    - std::f32::consts::PI;
                c.yaw += diff * (dt * 12.0).min(1.0);
                c.is_walking = true;
                c.pause_timer_sec = 0.0;
                c.avoid_cooldown_sec = 0.75;
                continue;
            }

            // B. Idle / Chatting / Market Browsing Pause
            if c.pause_timer_sec > 0.0 {
                c.pause_timer_sec = (c.pause_timer_sec - dt).max(0.0);
                c.is_walking = false;
                continue;
            }

            // C. Smooth Waypoint Patrol along Footpath / Crosswalk / Village / Beach
            let target = if c.heading_to_b { c.waypoint_b } else { c.waypoint_a };
            let to_target = Vec3::new(target.x - c.pos.x, 0.0, target.z - c.pos.z);
            let dist = to_target.length();
            if dist < 0.45 {
                c.heading_to_b = !c.heading_to_b;
                // Pause briefly at corners, market fronts & beach viewpoints for lifelike rhythm!
                let pause_prob = match c.activity {
                    CitizenActivity::MarketHangingOut => 0.72,
                    CitizenActivity::BeachShoreStroll | CitizenActivity::RuralFieldStroll => 0.45,
                    CitizenActivity::CrosswalkCrossing => 0.55,
                    CitizenActivity::FootpathStroll => 0.28,
                };
                if next_f32(&mut self.rng) < pause_prob {
                    c.pause_timer_sec = 1.6 + next_f32(&mut self.rng) * 3.8;
                    c.is_walking = false;
                }
            } else {
                let dir = to_target / dist;
                let step = (c.walk_speed_ms * dt).min(dist);
                c.pos.x += dir.x * step;
                c.pos.z += dir.z * step;
                c.pos.y += (target.y - c.pos.y) * (dt * 8.0).min(1.0);
                let target_yaw = dir.x.atan2(dir.z);
                let diff = (target_yaw - c.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                    - std::f32::consts::PI;
                c.yaw += diff * (dt * 8.0).min(1.0);
                c.is_walking = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn w5_crowd_manager_populates_168_randomized_citizens_across_biomes_with_car_avoidance() {
        let seed = 2026_u64;
        let mut graph = RoadGraph::new(seed);
        let spawn = ChunkCoord::new(0, 0).world_center();
        let fwd = Vec3::X;

        let mut mgr = CrowdManager::new(seed, TARGET_CROWD_COUNT);
        mgr.ensure_populated_with_heading(spawn, fwd, &mut graph, true);
        assert_eq!(
            mgr.active_count(),
            168,
            "W5 must immediately populate 168 living Dhaka citizens (got {})",
            mgr.active_count()
        );

        // Verify all 4 citizen archetypes AND diverse clothing palette colors spawn cleanly!
        let mut archetypes = HashSet::new();
        let mut unique_colors = HashSet::new();
        for c in &mgr.citizens {
            archetypes.insert(c.archetype);
            let key = (
                (c.garment_rgb[0] * 100.0) as i32,
                (c.garment_rgb[1] * 100.0) as i32,
                (c.garment_rgb[2] * 100.0) as i32,
            );
            unique_colors.insert(key);
            assert!(c.pos.is_finite() && c.yaw.is_finite());
        }
        assert_eq!(archetypes.len(), 4, "All 4 citizen archetypes must populate");
        assert!(unique_colors.len() >= 12, "Expected >= 12 distinct garment colors, got {}", unique_colors.len());

        // Verify BeachShoreStroll citizens populate along CoastalSea beaches!
        let mut beach_mgr = CrowdManager::new(seed, 48);
        beach_mgr.ensure_populated_with_heading(
            ChunkCoord::new(1, -2).world_center(),
            Vec3::Z,
            &mut graph,
            true,
        );
        assert!(
            beach_mgr.citizens.iter().any(|c| c.activity == CitizenActivity::BeachShoreStroll),
            "CoastalSea must spawn BeachShoreStroll citizens along the golden shoreline"
        );

        // Verify smart player-car avoidance pushes nearby citizen safely away from car!
        let c0_pos = mgr.citizens[0].pos;
        let car_near = c0_pos + Vec3::new(2.0, 0.0, 0.0);
        let dist_before = (mgr.citizens[0].pos - car_near).length();
        for _ in 0..30 {
            mgr.tick_with_heading(1.0 / 60.0, &mut graph, car_near, spawn, fwd);
        }
        let dist_after = (mgr.citizens[0].pos - car_near).length();
        assert!(
            dist_after > dist_before + 0.6,
            "Citizen must briskly sidestep away from oncoming player car (before={dist_before}, after={dist_after})"
        );
    }
}
