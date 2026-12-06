//! Deterministic `128m × 128m` Spatial Chunk Streaming Manager & 3-Ring LOD Lifecycle.
//!
//! Keeps integrated GPUs and browser memory locked at 60 FPS across an infinite Dhaka cityscape:
//!   - **Ring 0 (`3 × 3 = 9` chunks, `~384m`):** Full Rapier3D road/building colliders, street stalls,
//!     traffic signals, sky birds, live pedestrian & traffic AI, full shadows.
//!   - **Ring 1 (`5 × 5` outer ring = `16` chunks, `~640m`):** Visual GPU-instanced Dhaka buildings,
//!     shopping malls, and trees (NO Rapier3D physics colliders, NO heavy pedestrian AI).
//!   - **Ring 2 (`7 × 7` outer ring = `24` chunks, `~896m`):** Lightweight skyline horizon blocks
//!     fading smoothly into Dhaka atmospheric perspective mist.

use std::collections::HashMap;

use glam::Vec3;

use crate::components::{
    BirdComp, ChunkCoord, InteractableComp, InteractableKind, InstancedMeshRef, MeshClass,
    SignalPhase, TrafficSignalComp, Transform, Velocity, CHUNK_SIZE_M,
};
use crate::road_graph::ChunkRoadLayout;
use crate::world::OpenWorldEcs;

/// Chebyshev LOD ring radius constants (total active chunks = `(2*3+1)^2 = 49`!).
pub const RING0_RADIUS: i32 = 1; // 3x3 = 9 chunks (full physics + street life)
pub const RING1_RADIUS: i32 = 2; // 5x5 outer = 16 chunks (visual blocks & trees)
pub const RING2_RADIUS: i32 = 3; // 7x7 outer = 24 chunks (distant skyline impostors)

/// Active LOD tier of a loaded `128m × 128m` city chunk.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ChunkLodRing {
    /// Full Rapier3D static colliders, street-level Pan stalls, traffic signals, NPCs, birds & shadows.
    Ring0PhysicsAndAi = 0,
    /// Detailed GPU-instanced Dhaka buildings, malls & trees (no Rapier3D colliders).
    Ring1Visuals = 1,
    /// Ultra-light skyline silhouette blocks on the distant city horizon.
    Ring2Horizon = 2,
}

impl ChunkLodRing {
    #[inline]
    pub const fn from_ring_distance(dist: i32) -> Option<Self> {
        if dist <= RING0_RADIUS {
            Some(Self::Ring0PhysicsAndAi)
        } else if dist <= RING1_RADIUS {
            Some(Self::Ring1Visuals)
        } else if dist <= RING2_RADIUS {
            Some(Self::Ring2Horizon)
        } else {
            None
        }
    }
}

/// Iconic Dhaka urban neighborhood archetype deterministically assigned per `128m × 128m` chunk.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum DhakaDistrict {
    /// Gulshan / Banani inspired: glass shopping malls, wide boulevards, office towers & billboards.
    CommercialHub,
    /// Motijheel / Old Dhaka inspired: dense multi-story apartments, big/small shops, Pan/Tong stalls.
    OldTownBazaar,
    /// Dhanmondi / Uttara inspired: residential flats with balconies, lush Krishnachura & Banyan trees.
    ResidentialLane,
    /// Hatirjheel / Suhrawardy inspired: wide open green roadside playground fields & food carts!
    RoadsideParkField,
}

impl DhakaDistrict {
    pub fn for_chunk(coord: ChunkCoord, world_seed: u64) -> Self {
        // Keep spawn block (0,0) bustling commercial + immediate adjacent park field at (1,0)!
        if coord == ChunkCoord::new(0, 0) {
            return Self::CommercialHub;
        }
        if coord == ChunkCoord::new(1, 0) {
            return Self::RoadsideParkField;
        }
        if coord == ChunkCoord::new(0, 1) {
            return Self::OldTownBazaar;
        }
        // Macro-district clustering (2x2 blocks share a neighborhood vibe for organic city zoning!)
        let macro_c = ChunkCoord::new(coord.cx.div_euclid(2), coord.cz.div_euclid(2));
        let h = macro_c.deterministic_seed(world_seed ^ 0xD4A4_0001);
        match h % 10 {
            0..=2 => Self::CommercialHub,
            3..=5 => Self::OldTownBazaar,
            6..=7 => Self::ResidentialLane,
            _ => Self::RoadsideParkField,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::CommercialHub => "GULSHAN COMMERCIAL",
            Self::OldTownBazaar => "DHAKA BAZAAR",
            Self::ResidentialLane => "DHANMONDI LANE",
            Self::RoadsideParkField => "ROADSIDE PARK FIELD",
        }
    }
}

/// Deterministic summary of a Ring-0 building footprint so `dhaka-horizon` attaches exact Rapier3D boxes.
#[derive(Copy, Clone, Debug)]
pub struct ChunkStaticBoxCollider {
    pub center: Vec3,
    pub half_extents: Vec3,
}

/// Delta returned by `ChunkStreamer::update()` whenever the player crosses a `128m` chunk boundary.
#[derive(Clone, Debug, Default)]
pub struct ChunkStreamingDelta {
    pub center_changed: bool,
    pub new_center: ChunkCoord,
    pub loaded: Vec<(ChunkCoord, ChunkLodRing, DhakaDistrict)>,
    pub unloaded: Vec<ChunkCoord>,
    pub entered_ring0: Vec<(ChunkCoord, DhakaDistrict)>,
    pub left_ring0: Vec<ChunkCoord>,
    pub lod_changed: Vec<(ChunkCoord, ChunkLodRing, ChunkLodRing, DhakaDistrict)>,
}

impl ChunkStreamingDelta {
    #[inline]
    pub fn has_changes(&self) -> bool {
        !self.loaded.is_empty() || !self.unloaded.is_empty() || !self.lod_changed.is_empty()
    }
}

/// Manages the active 7×7 (49-chunk) streaming grid and updates `OpenWorldEcs` deterministically.
pub struct ChunkStreamer {
    pub world_seed: u64,
    pub current_center: Option<ChunkCoord>,
    pub loaded_chunks: HashMap<ChunkCoord, (ChunkLodRing, DhakaDistrict)>,
}

impl ChunkStreamer {
    pub fn new(world_seed: u64) -> Self {
        Self {
            world_seed,
            current_center: None,
            loaded_chunks: HashMap::with_capacity(64),
        }
    }

    pub fn reset(&mut self, world_seed: u64, world: &mut OpenWorldEcs) {
        let all_coords: Vec<ChunkCoord> = self.loaded_chunks.keys().copied().collect();
        for c in all_coords {
            world.unload_chunk(c);
        }
        self.loaded_chunks.clear();
        self.current_center = None;
        self.world_seed = world_seed;
    }

    /// Evaluates the player's current world position in O(1); only streams/unloads when crossing a 128m border!
    pub fn update(&mut self, player_pos: Vec3, world: &mut OpenWorldEcs) -> ChunkStreamingDelta {
        let center = ChunkCoord::from_world_pos(player_pos);
        if self.current_center == Some(center) {
            return ChunkStreamingDelta {
                center_changed: false,
                new_center: center,
                ..Default::default()
            };
        }

        self.current_center = Some(center);
        let mut delta = ChunkStreamingDelta {
            center_changed: true,
            new_center: center,
            ..Default::default()
        };

        // 1. Unload chunks now outside Ring 2 (dist > 3)
        let to_unload: Vec<ChunkCoord> = self
            .loaded_chunks
            .keys()
            .copied()
            .filter(|c| c.ring_distance(center) > RING2_RADIUS)
            .collect();
        for coord in to_unload {
            if let Some((old_ring, _)) = self.loaded_chunks.remove(&coord) {
                world.unload_chunk(coord);
                delta.unloaded.push(coord);
                if old_ring == ChunkLodRing::Ring0PhysicsAndAi {
                    delta.left_ring0.push(coord);
                }
            }
        }

        // 2. Load new chunks or promote/demote existing chunks inside the 7x7 window
        for dz in -RING2_RADIUS..=RING2_RADIUS {
            for dx in -RING2_RADIUS..=RING2_RADIUS {
                let coord = ChunkCoord::new(center.cx + dx, center.cz + dz);
                let dist = coord.ring_distance(center);
                let Some(target_ring) = ChunkLodRing::from_ring_distance(dist) else {
                    continue;
                };
                let district = DhakaDistrict::for_chunk(coord, self.world_seed);

                match self.loaded_chunks.get(&coord).copied() {
                    None => {
                        self.loaded_chunks.insert(coord, (target_ring, district));
                        populate_chunk_ecs(world, coord, target_ring, district);
                        delta.loaded.push((coord, target_ring, district));
                        if target_ring == ChunkLodRing::Ring0PhysicsAndAi {
                            delta.entered_ring0.push((coord, district));
                        }
                    }
                    Some((old_ring, _)) if old_ring != target_ring => {
                        self.loaded_chunks.insert(coord, (target_ring, district));
                        // Rebuild chunk's ECS entities at the new LOD tier cleanly (zero duplicates!)
                        world.unload_chunk(coord);
                        populate_chunk_ecs(world, coord, target_ring, district);
                        delta.lod_changed.push((coord, old_ring, target_ring, district));
                        if old_ring != ChunkLodRing::Ring0PhysicsAndAi
                            && target_ring == ChunkLodRing::Ring0PhysicsAndAi
                        {
                            delta.entered_ring0.push((coord, district));
                        } else if old_ring == ChunkLodRing::Ring0PhysicsAndAi
                            && target_ring != ChunkLodRing::Ring0PhysicsAndAi
                        {
                            delta.left_ring0.push(coord);
                        }
                    }
                    Some(_) => {}
                }
            }
        }

        delta
    }

    pub fn ring_counts(&self) -> (usize, usize, usize) {
        let mut r0 = 0;
        let mut r1 = 0;
        let mut r2 = 0;
        for &(ring, _) in self.loaded_chunks.values() {
            match ring {
                ChunkLodRing::Ring0PhysicsAndAi => r0 += 1,
                ChunkLodRing::Ring1Visuals => r1 += 1,
                ChunkLodRing::Ring2Horizon => r2 += 1,
            }
        }
        (r0, r1, r2)
    }

    pub fn current_district(&self) -> DhakaDistrict {
        self.current_center
            .and_then(|c| self.loaded_chunks.get(&c).map(|&(_, d)| d))
            .unwrap_or(DhakaDistrict::CommercialHub)
    }
}

/// Deterministic fast PRNG for reproducible chunk prop placement (zero external crate needed).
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

/// Computes deterministic building archetype + ground-based footprint dimensions for a quadrant lot.
fn quadrant_building_spec(
    coord: ChunkCoord,
    district: DhakaDistrict,
    qx: f32,
    qz: f32,
    r_h: f32,
    r_tint: f32,
) -> Option<(MeshClass, f32, f32, f32, f32, [f32; 4])> {
    if district == DhakaDistrict::RoadsideParkField && (qx > 0.0 || qz > 0.0) {
        // Leave 3 of 4 quadrants as open green roadside playground fields!
        return None;
    }
    // Landmark Dhaka Metropolitan Police Station (Thana) in NW quadrant of Spawn Chunk (0, 0)
    // and every 4th CommercialHub block!
    if district == DhakaDistrict::CommercialHub
        && qx < 0.0
        && qz > 0.0
        && ((coord.cx == 0 && coord.cz == 0) || (coord.cx.rem_euclid(4) == 0 && coord.cz.rem_euclid(4) == 0))
    {
        return Some((MeshClass::PoliceStation, 9.8, 7.25, 8.4, 1.0, [1.0, 1.0, 1.0, 0.0]));
    }

    let spec = match district {
        DhakaDistrict::CommercialHub => {
            if (coord.cx == 0 && coord.cz == 0 && qx > 0.0 && qz > 0.0) || r_tint > 0.48 {
                let y_scale = 0.90 + r_h * 0.25;
                (
                    MeshClass::ShoppingMall,
                    10.7,
                    11.75 * y_scale,
                    10.4,
                    y_scale,
                    [0.98, 0.99, 1.0, 0.0],
                )
            } else {
                let y_scale = 0.85 + r_h * 0.35;
                (
                    MeshClass::DhakaApartment,
                    8.8,
                    10.5 * y_scale,
                    8.8,
                    y_scale,
                    [0.98, 0.96, 0.94, 0.0],
                )
            }
        }
        DhakaDistrict::OldTownBazaar => {
            if r_tint > 0.42 {
                let y_scale = 0.92 + r_h * 0.20;
                (
                    MeshClass::CornerShopLarge,
                    8.0,
                    4.9 * y_scale,
                    7.4,
                    y_scale,
                    [1.0, 0.97, 0.94, 0.0],
                )
            } else {
                let y_scale = 0.80 + r_h * 0.28;
                (
                    MeshClass::DhakaApartment,
                    8.8,
                    10.5 * y_scale,
                    8.8,
                    y_scale,
                    [0.96, 0.92, 0.88, 0.0],
                )
            }
        }
        DhakaDistrict::ResidentialLane => {
            if r_tint < 0.25 {
                (
                    MeshClass::CornerShopSmall,
                    4.9,
                    2.4,
                    4.4,
                    1.0,
                    [1.0, 0.99, 0.97, 0.0],
                )
            } else {
                let y_scale = 0.78 + r_h * 0.32;
                (
                    MeshClass::DhakaApartment,
                    8.8,
                    10.5 * y_scale,
                    8.8,
                    y_scale,
                    [0.98, 0.96, 0.93, 0.0],
                )
            }
        }
        DhakaDistrict::RoadsideParkField => (
            MeshClass::CornerShopSmall,
            4.9,
            2.4,
            4.4,
            1.0,
            [1.0, 0.98, 0.95, 0.0],
        ),
    };
    Some(spec)
}

/// Computes deterministic Ring-0 building box colliders for a chunk (exact match with `populate_chunk_ecs`!).
pub fn chunk_building_colliders(
    coord: ChunkCoord,
    world_seed: u64,
    district: DhakaDistrict,
) -> Vec<ChunkStaticBoxCollider> {
    let center = coord.world_center();
    let mut rng = coord.deterministic_seed(world_seed);
    let mut out = Vec::with_capacity(8);

    // 4 quadrant lots around the chunk's central junction (+X/+Z, -X/+Z, +X/-Z, -X/-Z)
    for &qx in &[-1.0_f32, 1.0_f32] {
        for &qz in &[-1.0_f32, 1.0_f32] {
            let r_h = next_f32(&mut rng);
            let r_tint = next_f32(&mut rng);
            let Some((_class, hx, hy, hz, _y_scale, _tint)) =
                quadrant_building_spec(coord, district, qx, qz, r_h, r_tint)
            else {
                continue;
            };
            let bx = center.x + qx * 34.0;
            let bz = center.z + qz * 34.0;
            out.push(ChunkStaticBoxCollider {
                center: Vec3::new(bx, hy, bz),
                half_extents: Vec3::new(hx, hy, hz),
            });
        }
    }
    out
}

/// Populates a single `128m × 128m` chunk in `OpenWorldEcs` at its target `ChunkLodRing`.
pub fn populate_chunk_ecs(
    world: &mut OpenWorldEcs,
    coord: ChunkCoord,
    ring: ChunkLodRing,
    district: DhakaDistrict,
) {
    world.active_chunks.insert(coord);
    let center = coord.world_center();
    let mut rng = coord.deterministic_seed(world.world_seed);
    let lod = ring as u8;
    let road_layout = ChunkRoadLayout::generate(coord, world.world_seed);

    // 1. Quadrant Buildings (Ring 0 & Ring 1 get full ground-based Dhaka architecture; Ring 2 gets 1 skyline tower!)
    if ring == ChunkLodRing::Ring2Horizon {
        if district != DhakaDistrict::RoadsideParkField {
            let y_scale = 0.95 + next_f32(&mut rng) * 0.65;
            let class = if district == DhakaDistrict::CommercialHub {
                MeshClass::ShoppingMall
            } else {
                MeshClass::DhakaApartment
            };
            world.spawn_in_chunk(
                coord,
                lod,
                (
                    Transform {
                        pos: Vec3::new(center.x, 0.0, center.z),
                        rot: glam::Quat::IDENTITY,
                        scale: Vec3::new(1.25, y_scale, 1.25),
                    },
                    InstancedMeshRef::static_prop(class, [0.92, 0.93, 0.96, 0.0], false),
                ),
            );
        }
        return;
    }

    // Ring 0 & Ring 1: 4 district quadrant buildings grounded cleanly at y = 0.0, facing the central avenue!
    for &qx in &[-1.0_f32, 1.0_f32] {
        for &qz in &[-1.0_f32, 1.0_f32] {
            let r_h = next_f32(&mut rng);
            let r_tint = next_f32(&mut rng);
            let Some((class, _hx, _hy, _hz, y_scale, tint)) =
                quadrant_building_spec(coord, district, qx, qz, r_h, r_tint)
            else {
                continue;
            };
            let bx = center.x + qx * 34.0;
            let bz = center.z + qz * 34.0;
            // Face each storefront/portico (+Z in Blender) cleanly inward toward the chunk's East-West avenue!
            let yaw = if qz > 0.0 { std::f32::consts::PI } else { 0.0 };
            world.spawn_in_chunk(
                coord,
                lod,
                (
                    Transform {
                        pos: Vec3::new(bx, 0.0, bz),
                        rot: glam::Quat::from_rotation_y(yaw),
                        scale: Vec3::new(1.0, y_scale, 1.0),
                    },
                    InstancedMeshRef::static_prop(class, tint, ring == ChunkLodRing::Ring0PhysicsAndAi),
                ),
            );
        }
    }

    // 2. Roadside Diverse Trees (Krishnachura, Banyan, Palm) lining avenues & green parks (Ring 0 & Ring 1)
    let tree_count = match district {
        DhakaDistrict::RoadsideParkField => 12,
        DhakaDistrict::ResidentialLane => 8,
        _ => 6,
    };
    for idx in 0..tree_count {
        let side = if idx % 2 == 0 { 1.0_f32 } else { -1.0_f32 };
        let t_off = ((idx as f32 / tree_count as f32) - 0.5) * (CHUNK_SIZE_M - 24.0);
        let jitter = (next_f32(&mut rng) - 0.5) * 4.0;
        let (tx, tz) = if district == DhakaDistrict::RoadsideParkField && idx >= 4 {
            // Cluster shade trees around the perimeter of the open green playground field!
            (
                center.x + 18.0 + next_f32(&mut rng) * 38.0,
                center.z - 46.0 + next_f32(&mut rng) * 92.0,
            )
        } else if idx % 4 < 2 {
            (center.x + side * 15.0 + jitter, center.z + t_off)
        } else {
            (center.x + t_off, center.z + side * 15.0 + jitter)
        };
        // Avoid placing trees inside any active road asphalt or footpath corridor
        if road_layout.corridor_contains_point(Vec3::new(tx, 0.0, tz), 1.5) {
            continue;
        }
        let scale = 0.8 + next_f32(&mut rng) * 0.55;
        let tree_class = match idx % 3 {
            0 => MeshClass::TreeKrishnachura,
            1 => MeshClass::TreeBanyan,
            _ => MeshClass::TreePalm,
        };
        let tree_tint = if tree_class == MeshClass::TreeKrishnachura {
            [1.08, 0.86, 0.72, 0.0] // Warm flame-red Krishnachura blossom warmth!
        } else {
            [0.88 + next_f32(&mut rng) * 0.2, 0.96, 0.84, 0.0]
        };
        world.spawn_in_chunk(
            coord,
            lod,
            (
                Transform {
                    pos: Vec3::new(tx, 0.0, tz),
                    rot: glam::Quat::from_rotation_y(next_f32(&mut rng) * std::f32::consts::TAU),
                    scale: Vec3::splat(scale),
                },
                InstancedMeshRef::static_prop(tree_class, tree_tint, false),
            ),
        );
    }

    // 3. Ring-0 Only Street-Level Life: Pan/Tea Stalls, Food Carts, Traffic Signal & Sky Birds!
    if ring != ChunkLodRing::Ring0PhysicsAndAi {
        return;
    }

    // Pan (Betel Leaf) & Tong Tea Stall grounded cleanly on footpath corner (y = 0.16)
    let stall_pos = Vec3::new(center.x + 15.8, 0.16, center.z + 18.0);
    world.spawn_in_chunk(
        coord,
        lod,
        (
            Transform::from_pos_yaw(stall_pos, -std::f32::consts::FRAC_PI_2),
            InstancedMeshRef::static_prop(MeshClass::PanTeaStall, [1.0, 1.0, 1.0, 0.0], true),
            InteractableComp {
                kind: InteractableKind::PanTeaStall,
                cost_bdt: 20,
                radius_m: 3.5,
            },
        ),
    );

    // Mobile Fuchka / Chotpoti Street Food Cart + Roadside Seating Bench + Overhead Billboard & Banner!
    let cart_pos = Vec3::new(center.x - 15.8, 0.16, center.z + 22.0);
    world.spawn_in_chunk(
        coord,
        lod,
        (
            Transform::from_pos_yaw(cart_pos, std::f32::consts::FRAC_PI_2),
            InstancedMeshRef::static_prop(MeshClass::StreetFoodCart, [1.0, 1.0, 1.0, 0.0], true),
            InteractableComp {
                kind: InteractableKind::StreetFoodCart,
                cost_bdt: 30,
                radius_m: 3.5,
            },
        ),
    );
    let bench_pos = Vec3::new(center.x + 16.0, 0.16, center.z - 22.0);
    world.spawn_in_chunk(
        coord,
        lod,
        (
            Transform::from_pos_yaw(bench_pos, -std::f32::consts::FRAC_PI_2),
            InstancedMeshRef::static_prop(MeshClass::RoadsideBench, [1.0, 1.0, 1.0, 0.0], false),
            InteractableComp {
                kind: InteractableKind::ParkBench,
                cost_bdt: 0,
                radius_m: 2.8,
            },
        ),
    );
    if district == DhakaDistrict::CommercialHub || district == DhakaDistrict::OldTownBazaar {
        world.spawn_in_chunk(
            coord,
            lod,
            (
                Transform::from_pos_yaw(Vec3::new(center.x - 18.0, 0.0, center.z - 26.0), 0.35),
                InstancedMeshRef::static_prop(MeshClass::OverheadBillboard, [1.0, 1.0, 1.0, 0.0], true),
            ),
        );
    }
    world.spawn_in_chunk(
        coord,
        lod,
        (
            Transform::from_pos_yaw(Vec3::new(center.x + 13.8, 0.16, center.z + 36.0), 0.0),
            InstancedMeshRef::static_prop(MeshClass::RoadsideBanner, [1.0, 1.0, 1.0, 0.0], false),
        ),
    );

    // Intersection Traffic Signal Controller & Cantilevered Signal Pole (only at 3-way & 4-way junctions!)
    if road_layout.has_traffic_signal {
        let inter_id = ((coord.cx as u32).wrapping_mul(73856093)) ^ ((coord.cz as u32).wrapping_mul(19349663));
        let sig_offset = road_layout.hub_half_extent + 1.8;
        world.spawn_in_chunk(
            coord,
            lod,
            (
                Transform::from_pos_yaw(Vec3::new(center.x + sig_offset, 0.16, center.z + sig_offset), std::f32::consts::PI),
                InstancedMeshRef::static_prop(MeshClass::TrafficSignal, [1.0, 1.0, 1.0, 0.0], true),
                TrafficSignalComp {
                    intersection_id: inter_id,
                    phase: if (coord.cx + coord.cz) % 2 == 0 {
                        SignalPhase::NorthSouthGreen
                    } else {
                        SignalPhase::EastWestGreen
                    },
                    timer_sec: (next_f32(&mut rng) * 8.0),
                },
            ),
        );
    }

    // 3 circling Dhaka sky birds per Ring-0 chunk (9 chunks × 3 = 27 live birds overhead!)
    for b in 0..3u16 {
        let flock_id = (((coord.cx & 0xF) << 8) ^ ((coord.cz & 0xF) << 4) ^ (b as i32)) as u16;
        world.spawn_in_chunk(
            coord,
            lod,
            (
                Transform::from_pos(Vec3::new(
                    center.x + (b as f32 - 1.0) * 14.0,
                    26.0 + (b as f32) * 3.5,
                    center.z,
                )),
                Velocity::default(),
                BirdComp {
                    flock_id,
                    wing_phase: next_f32(&mut rng),
                    cruise_altitude: 25.0 + (b as f32) * 4.0,
                    home_center: center,
                },
                InstancedMeshRef::static_prop(MeshClass::SkyBird, [0.14, 0.15, 0.18, 0.0], false),
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_streamer_maintains_exact_3_ring_counts_and_zero_leaks_across_long_drive() {
        let mut world = OpenWorldEcs::new(2026);
        let mut streamer = ChunkStreamer::new(2026);

        // Initial load at origin -> 9 Ring0 + 16 Ring1 + 24 Ring2 = 49 active chunks!
        let d0 = streamer.update(Vec3::new(10.0, 0.0, 10.0), &mut world);
        assert!(d0.center_changed);
        assert_eq!(d0.loaded.len(), 49);
        assert_eq!(d0.entered_ring0.len(), 9);
        assert_eq!(streamer.ring_counts(), (9, 16, 24));
        assert_eq!(world.active_chunk_count(), 49);
        let initial_entities = world.entity_count();
        assert!(initial_entities > 150, "Expected rich 49-chunk city entities, got {initial_entities}");

        // Moving inside the same chunk must be a zero-work O(1) no-op!
        let noop = streamer.update(Vec3::new(90.0, 0.0, 90.0), &mut world);
        assert!(!noop.center_changed);
        assert!(!noop.has_changes());

        // Drive 30 chunks east (+3.84 km) and verify zero leaked chunks or unbounded entity growth!
        for step in 1..=30 {
            let pos = Vec3::new((step as f32) * CHUNK_SIZE_M + 12.0, 0.0, 12.0);
            let d = streamer.update(pos, &mut world);
            assert!(d.center_changed);
            assert_eq!(d.loaded.len(), 7, "Crossing 1 chunk east must load 7 new Ring-2 column chunks");
            assert_eq!(d.unloaded.len(), 7, "Crossing 1 chunk east must unload 7 trailing chunks");
            assert_eq!(d.entered_ring0.len(), 3, "Crossing 1 chunk east must promote 3 chunks to Ring 0");
            assert_eq!(d.left_ring0.len(), 3, "Crossing 1 chunk east must demote 3 chunks out of Ring 0");
            assert_eq!(streamer.ring_counts(), (9, 16, 24));
            assert_eq!(world.active_chunk_count(), 49);
        }

        // Entity count stays tightly bounded (zero memory/entity leak after 3.84 km drive!)
        assert!(
            world.entity_count() < initial_entities * 2,
            "Entity leak detected: started {initial_entities}, now {}",
            world.entity_count()
        );
    }
}
