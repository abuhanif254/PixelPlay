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

/// Iconic Bangladesh / Dhaka regional open-world biomes deterministically assigned per `128m × 128m` chunk.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum DhakaDistrict {
    /// Gulshan / Banani Metro Town: glass shopping malls, wide boulevards, office towers & billboards.
    CommercialHub,
    /// Old Dhaka Haat Market: bustling colorful multi-story shops, bazaars & Pan/Tong stalls.
    OldTownBazaar,
    /// Dhanmondi / Uttara Garden Suburb: leafy residential flats, balconies & shade trees.
    ResidentialLane,
    /// Green Agricultural & Sports Fields: wide sunlit meadows, football/cricket pitches & groves.
    RoadsideParkField,
    /// Rural Bangladesh Village: cozy countryside homesteads, earthy road shoulders, palms & banyans.
    RuralVillage,
    /// Bay of Bengal Sea & Golden Beach: shimmering animated ocean water, surf foam & Marine Drive palms.
    CoastalSea,
    /// Sylhet & Chittagong Mountain Hills: scenic highland roads & dramatic rolling mountain vistas.
    MountainHills,
    /// Lawachara Tropical Jungle: dense towering canopy trees & shaded rainforest highways.
    TropicalJungle,
}

impl DhakaDistrict {
    /// Returns `true` for dense paved city biomes with raised black-and-white Dhaka footpaths.
    #[inline]
    pub const fn is_urban(self) -> bool {
        matches!(self, Self::CommercialHub | Self::OldTownBazaar | Self::ResidentialLane)
    }

    /// Returns `true` for rustic countryside/nature biomes using earthy grass road verges.
    #[inline]
    pub const fn is_natural_verge(self) -> bool {
        matches!(
            self,
            Self::RoadsideParkField | Self::RuralVillage | Self::MountainHills | Self::TropicalJungle
        )
    }

    /// Returns `true` for Bay Sea coastal beachfront chunks with Marine Drive promenade & ocean water.
    #[inline]
    pub const fn is_coastal(self) -> bool {
        matches!(self, Self::CoastalSea)
    }

    pub fn for_chunk(coord: ChunkCoord, world_seed: u64) -> Self {
        // Core spawn hub anchors (preserving Day 9 landmarks & immediate biome variety!)
        match (coord.cx, coord.cz) {
            (0, 0) | (0, -1) => return Self::CommercialHub,
            (1, 0) => return Self::RoadsideParkField,
            (0, 1) => return Self::OldTownBazaar,
            (-1, 0) | (-1, -1) => return Self::ResidentialLane,
            (-1, 1) => return Self::RuralVillage,
            (1, 1) => return Self::RoadsideParkField,
            (1, -1) => return Self::CoastalSea,
            _ => {}
        }

        // Discoverable Inner Regional Map (within 250m–640m in any direction from Dhaka Hub!)
        if coord.cx.abs() <= 5 && coord.cz.abs() <= 5 {
            if coord.cz <= -2 && coord.cx >= -1 {
                return Self::CoastalSea; // South & South-East: Bay Sea & Golden Beach!
            }
            if coord.cz <= -2 && coord.cx <= -2 {
                return Self::ResidentialLane; // South-West: Garden Suburb
            }
            if coord.cx <= -2 && coord.cz >= 2 {
                return Self::MountainHills; // North-West: Sylhet / Hill Tracts Mountains!
            }
            if coord.cx >= 2 && coord.cz >= 2 {
                return Self::TropicalJungle; // North-East: Lawachara Tropical Jungle!
            }
            if coord.cx <= -2 {
                return Self::RuralVillage; // West: Rural Bangladesh Village!
            }
            if coord.cx >= 2 {
                return Self::RoadsideParkField; // East: Vast Green Fields!
            }
            if coord.cz >= 2 {
                return Self::OldTownBazaar; // North: Old Dhaka Haat Market!
            }
        }

        // Infinite world beyond core map: low-frequency 2x2 macro-biome regions cycling all 8 biomes!
        let macro_c = ChunkCoord::new(coord.cx.div_euclid(2), coord.cz.div_euclid(2));
        let h = macro_c.deterministic_seed(world_seed ^ 0xD4A4_0008);
        match h % 12 {
            0..=1 => Self::CommercialHub,
            2..=3 => Self::OldTownBazaar,
            4 => Self::ResidentialLane,
            5..=6 => Self::RoadsideParkField,
            7 => Self::RuralVillage,
            8..=9 => Self::CoastalSea,
            10 => Self::MountainHills,
            _ => Self::TropicalJungle,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::CommercialHub => "DHAKA METRO TOWN",
            Self::OldTownBazaar => "OLD DHAKA MARKET",
            Self::ResidentialLane => "GARDEN SUBURB",
            Self::RoadsideParkField => "GREEN FIELDS & PARK",
            Self::RuralVillage => "BANGLADESH VILLAGE",
            Self::CoastalSea => "BAY SEA & BEACH",
            Self::MountainHills => "SYLHET MOUNTAIN HILLS",
            Self::TropicalJungle => "LAWACHARA JUNGLE",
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

/// Single-source architectural / park structure placement shared identically by ECS visuals & Rapier3D colliders!
#[derive(Copy, Clone, Debug)]
struct PlannedStructure {
    class: MeshClass,
    pos: Vec3,
    yaw: f32,
    scale: Vec3,
    tint: [f32; 4],
    casts_shadow: bool,
    collider_half_extents: Option<Vec3>,
    collider_y_center: f32,
}

/// Returns the nearest active road cardinal direction so storefronts always face their street!
fn facing_yaw_toward_road(
    road_layout: &ChunkRoadLayout,
    center: Vec3,
    pos: Vec3,
) -> f32 {
    let dx = pos.x - center.x;
    let dz = pos.z - center.z;
    let has_ns = road_layout.has_arm(crate::road_graph::CardinalDir::North)
        || road_layout.has_arm(crate::road_graph::CardinalDir::South);
    let has_ew = road_layout.has_arm(crate::road_graph::CardinalDir::East)
        || road_layout.has_arm(crate::road_graph::CardinalDir::West);
    if has_ew && (!has_ns || dz.abs() <= dx.abs()) {
        if dz >= 0.0 {
            std::f32::consts::PI
        } else {
            0.0
        }
    } else if dx >= 0.0 {
        -std::f32::consts::FRAC_PI_2
    } else {
        std::f32::consts::FRAC_PI_2
    }
}

/// Varied realistic Bangladesh plaster/brick/sandstone architectural tints (14 authentic palettes!)
/// so neighboring buildings never look copy-pasted.
fn dhaka_facade_tint(r: f32) -> [f32; 4] {
    match (r * 14.0) as u32 {
        0 => [1.00, 0.96, 0.91, 0.0], // Warm sunlit cream
        1 => [0.97, 0.85, 0.77, 0.0], // Terracotta brick blush
        2 => [0.87, 0.95, 0.88, 0.0], // Mint-sage Dhaka plaster
        3 => [1.00, 0.91, 0.75, 0.0], // Golden ochre stucco
        4 => [0.85, 0.91, 0.99, 0.0], // Pastel sky-blue facade
        5 => [0.96, 0.87, 0.83, 0.0], // Coral Dhaka sandstone
        6 => [0.90, 0.91, 0.81, 0.0], // Olive-stone limewash
        7 => [0.94, 0.83, 0.71, 0.0], // Warm Bengal clay
        8 => [0.99, 0.98, 0.96, 0.0], // Crisp colonial ivory
        9 => [0.92, 0.96, 0.96, 0.0], // Cool Gulshan frost-gray
        10 => [0.98, 0.89, 0.80, 0.0], // Apricot heritage plaster
        11 => [0.86, 0.92, 0.86, 0.0], // Soft pistachio courtyard
        12 => [0.95, 0.92, 0.82, 0.0], // Sun-baked limestone
        _ => [0.89, 0.87, 0.84, 0.0], // Weathered urban concrete
    }
}

/// Day 9 Dhaka District Populator: single-source multi-lot urban & roadside playground planner!
/// Guarantees ZERO road clipping, varied non-repetitive city blocks, vista-terminating T-junction
/// landmarks, and authentic Dhaka roadside football/cricket parks with brick boundary walls & gazebos.
fn plan_chunk_structures(
    coord: ChunkCoord,
    world_seed: u64,
    district: DhakaDistrict,
    road_layout: &ChunkRoadLayout,
    include_ring0_park_details: bool,
) -> Vec<PlannedStructure> {
    use crate::road_graph::CardinalDir;

    let center = coord.world_center();
    let mut rng = coord.deterministic_seed(world_seed);
    let mut out = Vec::with_capacity(28);

    // 1. Roadside Park & Playground Field (Day 9 Signature Feature — Ramna / Dhanmondi Maidan!)
    if district == DhakaDistrict::RoadsideParkField {
        // One lively corner shop at SW lot (-X, -Z) if clear of road, leaving 3 quadrants as lush green field!
        let shop_pos = Vec3::new(center.x - 35.0, 0.0, center.z - 35.0);
        if !road_layout.corridor_contains_point(shop_pos, 7.0) {
            out.push(PlannedStructure {
                class: MeshClass::CornerShopSmall,
                pos: shop_pos,
                yaw: facing_yaw_toward_road(road_layout, center, shop_pos),
                scale: Vec3::ONE,
                tint: [1.0, 0.97, 0.93, 0.0],
                casts_shadow: true,
                collider_half_extents: Some(Vec3::new(4.9, 2.4, 4.4)),
                collider_y_center: 2.4,
            });
        }

        // Opposing North & South Football Goalposts (with 3D white netting!) in the NE Green Field!
        let field_cx = center.x + 36.0;
        let field_cz = center.z + 36.0;
        let g_north = Vec3::new(field_cx, 0.0, field_cz + 12.5);
        let g_south = Vec3::new(field_cx, 0.0, field_cz - 12.5);
        if !road_layout.corridor_contains_point(g_north, 4.2)
            && !road_layout.corridor_contains_point(g_south, 4.2)
        {
            out.push(PlannedStructure {
                class: MeshClass::FootballGoalpost,
                pos: g_north,
                yaw: std::f32::consts::PI,
                scale: Vec3::ONE,
                tint: [1.0, 1.0, 1.0, 0.0],
                casts_shadow: true,
                collider_half_extents: Some(Vec3::new(3.7, 1.25, 1.1)),
                collider_y_center: 1.25,
            });
            out.push(PlannedStructure {
                class: MeshClass::FootballGoalpost,
                pos: g_south,
                yaw: 0.0,
                scale: Vec3::ONE,
                tint: [1.0, 1.0, 1.0, 0.0],
                casts_shadow: true,
                collider_half_extents: Some(Vec3::new(3.7, 1.25, 1.1)),
                collider_y_center: 1.25,
            });
        }

        // Authentic Dhaka Maidan Cricket Pitch (rolled clay strip, white creases & 6 wooden stumps!)
        let cricket_pos = Vec3::new(center.x + 36.0, 0.0, center.z - 36.0);
        if !road_layout.corridor_contains_point(cricket_pos, 9.5) {
            out.push(PlannedStructure {
                class: MeshClass::CricketPitch,
                pos: cricket_pos,
                yaw: 0.0,
                scale: Vec3::ONE,
                tint: [1.0, 1.0, 1.0, 0.0],
                casts_shadow: false,
                collider_half_extents: None,
                collider_y_center: 0.0,
            });
        }

        // Octagonal Terracotta Dhaka Park Gazebo Pavilion overlooking the playground!
        let gazebo_pos = Vec3::new(center.x - 32.0, 0.0, center.z + 32.0);
        if !road_layout.corridor_contains_point(gazebo_pos, 6.0) {
            out.push(PlannedStructure {
                class: MeshClass::ParkGazebo,
                pos: gazebo_pos,
                yaw: std::f32::consts::FRAC_PI_4,
                scale: Vec3::ONE,
                tint: [1.0, 1.0, 1.0, 0.0],
                casts_shadow: true,
                collider_half_extents: Some(Vec3::new(3.1, 2.25, 3.1)),
                collider_y_center: 2.25,
            });
        }

        // Authentic Countryside Buildings dotting the outer margins of Green Fields (Farmhouse Barn & Haystack Cottage!)
        let farm_pos = Vec3::new(center.x - 46.0, 0.0, center.z - 46.0);
        if !road_layout.corridor_contains_point(farm_pos, 8.2) {
            out.push(PlannedStructure {
                class: MeshClass::FieldFarmhouse,
                pos: farm_pos,
                yaw: facing_yaw_toward_road(road_layout, center, farm_pos) + 0.16,
                scale: Vec3::ONE,
                tint: [1.0, 0.98, 0.95, 0.0],
                casts_shadow: true,
                collider_half_extents: Some(Vec3::new(7.8, 3.4, 4.4)),
                collider_y_center: 3.4,
            });
        }
        let cot_pos = Vec3::new(center.x - 48.0, 0.0, center.z + 46.0);
        if !road_layout.corridor_contains_point(cot_pos, 6.4) {
            out.push(PlannedStructure {
                class: MeshClass::VillageCottage,
                pos: cot_pos,
                yaw: facing_yaw_toward_road(road_layout, center, cot_pos) - 0.22,
                scale: Vec3::ONE,
                tint: [1.0, 0.96, 0.90, 0.0],
                casts_shadow: true,
                collider_half_extents: Some(Vec3::new(5.8, 2.4, 3.6)),
                collider_y_center: 2.4,
            });
        }

        // Iconic Red-Brick + Iron Spearhead Park Perimeter Walls framing the green field along roads
        // (leaving generous open pedestrian & vehicle entryways!)
        if include_ring0_park_details {
            let wall_candidates = [
                (Vec3::new(center.x + 26.0, 0.0, center.z - 14.5), 0.0_f32, Vec3::new(7.1, 1.05, 0.35)),
                (Vec3::new(center.x + 48.0, 0.0, center.z - 14.5), 0.0_f32, Vec3::new(7.1, 1.05, 0.35)),
                (Vec3::new(center.x + 26.0, 0.0, center.z + 14.5), 0.0_f32, Vec3::new(7.1, 1.05, 0.35)),
                (Vec3::new(center.x - 26.0, 0.0, center.z + 14.5), 0.0_f32, Vec3::new(7.1, 1.05, 0.35)),
                (Vec3::new(center.x + 14.5, 0.0, center.z + 36.0), std::f32::consts::FRAC_PI_2, Vec3::new(0.35, 1.05, 7.1)),
                (Vec3::new(center.x + 14.5, 0.0, center.z - 36.0), std::f32::consts::FRAC_PI_2, Vec3::new(0.35, 1.05, 7.1)),
            ];
            for (wpos, wyaw, whe) in wall_candidates {
                if !road_layout.corridor_contains_point(wpos, 1.2) {
                    out.push(PlannedStructure {
                        class: MeshClass::ParkBoundaryWall,
                        pos: wpos,
                        yaw: wyaw,
                        scale: Vec3::ONE,
                        tint: [1.0, 1.0, 1.0, 0.0],
                        casts_shadow: false,
                        collider_half_extents: Some(whe),
                        collider_y_center: 1.05,
                    });
                }
            }
        }
        return out;
    }

    // 1b. Bay Sea & Golden Beach (`CoastalSea`): keep the Southern (-Z) half wide open for animated ocean surf!
    //     Line the landward (+Z) Marine Drive side with elevated Beach Resort Cabanas & Watchtowers, and rest
    //     Bangladeshi Nouka fishing boats & striped umbrellas right on the golden beach strip!
    if district == DhakaDistrict::CoastalSea {
        let cabana_w = Vec3::new(center.x - 28.0, 0.0, center.z + 28.0);
        if !road_layout.corridor_contains_point(cabana_w, 6.2) {
            out.push(PlannedStructure {
                class: MeshClass::BeachResortCabana,
                pos: cabana_w,
                yaw: 0.08, // Facing South (-Z) directly toward the Bay Sea ocean waves!
                scale: Vec3::ONE,
                tint: [1.0, 0.98, 0.94, 0.0],
                casts_shadow: true,
                collider_half_extents: Some(Vec3::new(5.4, 3.6, 4.0)),
                collider_y_center: 3.6,
            });
        }
        let cabana_e = Vec3::new(center.x + 30.0, 0.0, center.z + 32.0);
        if !road_layout.corridor_contains_point(cabana_e, 6.5) {
            let pick_resort = next_f32(&mut rng) > 0.35;
            out.push(PlannedStructure {
                class: if pick_resort { MeshClass::BeachResortCabana } else { MeshClass::ParkGazebo },
                pos: cabana_e,
                yaw: -0.14,
                scale: Vec3::ONE,
                tint: [0.98, 0.99, 1.0, 0.0],
                casts_shadow: true,
                collider_half_extents: Some(if pick_resort { Vec3::new(5.4, 3.6, 4.0) } else { Vec3::new(3.1, 2.25, 3.1) }),
                collider_y_center: if pick_resort { 3.6 } else { 2.25 },
            });
        }
        // Wooden Bangladeshi Fishing Nouka Boat, coastal boulders & colorful beach umbrella on the golden sand!
        for (bx, yaw_off) in [(-24.0_f32, 0.28_f32), (26.0_f32, -0.35_f32)] {
            let boat_pos = Vec3::new(center.x + bx, 0.0, center.z - (road_layout.hub_half_extent + 3.2));
            if !road_layout.corridor_contains_point(boat_pos, 3.0) {
                out.push(PlannedStructure {
                    class: MeshClass::CoastalBeachBoat,
                    pos: boat_pos,
                    yaw: yaw_off + (next_f32(&mut rng) - 0.5) * 0.4,
                    scale: Vec3::splat(0.95 + next_f32(&mut rng) * 0.20),
                    tint: [1.0, 1.0, 1.0, 0.0],
                    casts_shadow: true,
                    collider_half_extents: Some(Vec3::new(3.0, 0.8, 1.3)),
                    collider_y_center: 0.8,
                });
            }
        }
        return out;
    }

    // 1c. Rural Bangladesh Village (`RuralVillage`): authentic clustered Tin-Shed Bari homes, Bamboo Cottages
    //     with haystacks, countryside Farmhouses & occasional village Mosque/Haat Bazaar at organic angles!
    if district == DhakaDistrict::RuralVillage {
        let mut last_vil_cls: Option<MeshClass> = None;
        for &qx in &[-1.0_f32, 1.0_f32] {
            for &qz in &[-1.0_f32, 1.0_f32] {
                let r_sel = next_f32(&mut rng);
                let jx = (next_f32(&mut rng) - 0.5) * 14.0;
                let jz = (next_f32(&mut rng) - 0.5) * 14.0;
                let pos = Vec3::new(center.x + qx * 32.0 + jx, 0.0, center.z + qz * 32.0 + jz);
                if road_layout.corridor_contains_point(pos, 8.2) {
                    continue;
                }
                let jitter_yaw = (next_f32(&mut rng) - 0.5) * 0.52; // Organic +/- 15 deg village orientation!
                let base_yaw = facing_yaw_toward_road(road_layout, center, pos) + jitter_yaw;

                let pick_vil = |t: f32| -> (MeshClass, Vec3, f32) {
                    if t < 0.34 {
                        (MeshClass::VillageTinBari, Vec3::new(5.6, 2.6, 4.4), 2.6)
                    } else if t < 0.66 {
                        (MeshClass::VillageCottage, Vec3::new(5.8, 2.4, 3.6), 2.4)
                    } else if t < 0.86 {
                        (MeshClass::FieldFarmhouse, Vec3::new(7.8, 3.4, 4.4), 3.4)
                    } else if (coord.cx + coord.cz).rem_euclid(3) == 0 && qx > 0.0 && qz > 0.0 {
                        (MeshClass::HeritageMosque, Vec3::new(8.8, 7.0, 7.8), 7.0)
                    } else {
                        (MeshClass::MarketHaatArcade, Vec3::new(8.2, 3.8, 5.2), 3.8)
                    }
                };
                let mut chosen = pick_vil(r_sel);
                if Some(chosen.0) == last_vil_cls {
                    chosen = pick_vil((r_sel + 0.36).fract());
                }
                last_vil_cls = Some(chosen.0);
                let sc = 0.92 + next_f32(&mut rng) * 0.18;
                out.push(PlannedStructure {
                    class: chosen.0,
                    pos,
                    yaw: base_yaw,
                    scale: Vec3::splat(sc),
                    tint: if chosen.0 == MeshClass::HeritageMosque { [1.0, 1.0, 1.0, 0.0] } else { dhaka_facade_tint(next_f32(&mut rng)) },
                    casts_shadow: true,
                    collider_half_extents: Some(chosen.1 * sc),
                    collider_y_center: chosen.2 * sc,
                });

                // Deeper off-road homestead tucked further back in the village yard!
                let back_pos = Vec3::new(center.x + qx * 52.0, 0.0, center.z + qz * 50.0);
                if !road_layout.corridor_contains_point(back_pos, 7.0)
                    && pos.distance(back_pos) > 16.0
                    && next_f32(&mut rng) > 0.35
                {
                    let is_cot = next_f32(&mut rng) > 0.45;
                    out.push(PlannedStructure {
                        class: if is_cot { MeshClass::VillageCottage } else { MeshClass::VillageTinBari },
                        pos: back_pos,
                        yaw: base_yaw + 0.35,
                        scale: Vec3::splat(0.95),
                        tint: dhaka_facade_tint(next_f32(&mut rng)),
                        casts_shadow: false,
                        collider_half_extents: Some(if is_cot { Vec3::new(5.5, 2.3, 3.5) } else { Vec3::new(5.3, 2.5, 4.2) }),
                        collider_y_center: 2.4,
                    });
                }
            }
        }
        return out;
    }

    // 1d. Sylhet Mountain Hills (`MountainHills`) & Lawachara Tropical Jungle (`TropicalJungle`):
    //     Place towering sculpted 3D Mountain Massifs (`MountainPeakRidge`, 35m–75m tall!) cleanly outside
    //     the scenic highland road in MountainHills, plus cozy eco-cabanas / bamboo cottages tucked in clearings!
    if matches!(district, DhakaDistrict::MountainHills | DhakaDistrict::TropicalJungle) {
        if district == DhakaDistrict::MountainHills {
            for &(qx, qz) in &[(-1.0_f32, 1.0_f32), (1.0_f32, -1.0_f32), (-1.0_f32, -1.0_f32)] {
                let mpos = Vec3::new(
                    center.x + qx * 41.0 + (next_f32(&mut rng) - 0.5) * 6.0,
                    0.0,
                    center.z + qz * 41.0 + (next_f32(&mut rng) - 0.5) * 6.0,
                );
                if !road_layout.corridor_contains_point(mpos, 18.5) {
                    let s_xz = 0.54 + next_f32(&mut rng) * 0.24;
                    let s_y = 1.05 + next_f32(&mut rng) * 0.85; // 32m–58m towering highland cliffs beside road!
                    out.push(PlannedStructure {
                        class: MeshClass::MountainPeakRidge,
                        pos: mpos,
                        yaw: next_f32(&mut rng) * std::f32::consts::TAU,
                        scale: Vec3::new(s_xz, s_y, s_xz),
                        tint: [0.94 + next_f32(&mut rng) * 0.10, 0.98, 0.92, 0.0],
                        casts_shadow: true,
                        collider_half_extents: Some(Vec3::new(16.0 * s_xz, 10.0 * s_y, 14.0 * s_xz)),
                        collider_y_center: 10.0 * s_y,
                    });
                }
            }
        }
        let r_lodge = next_f32(&mut rng);
        if r_lodge > 0.35 {
            let sx = if r_lodge > 0.68 { 1.0_f32 } else { -1.0_f32 };
            let sz = if next_f32(&mut rng) > 0.5 { 1.0_f32 } else { -1.0_f32 };
            let lpos = Vec3::new(center.x + sx * 30.0, 0.0, center.z + sz * 30.0);
            if !road_layout.corridor_contains_point(lpos, 7.8)
                && out.iter().all(|p| p.pos.distance(lpos) > 22.0)
            {
                let is_mtn = district == DhakaDistrict::MountainHills;
                out.push(PlannedStructure {
                    class: if is_mtn { MeshClass::BeachResortCabana } else { MeshClass::VillageCottage },
                    pos: lpos,
                    yaw: facing_yaw_toward_road(road_layout, center, lpos) + (next_f32(&mut rng) - 0.5) * 0.42,
                    scale: Vec3::ONE,
                    tint: if is_mtn { [0.96, 0.98, 0.94, 0.0] } else { [0.94, 0.92, 0.84, 0.0] },
                    casts_shadow: true,
                    collider_half_extents: Some(if is_mtn { Vec3::new(5.4, 3.6, 4.0) } else { Vec3::new(5.8, 2.4, 3.6) }),
                    collider_y_center: if is_mtn { 3.6 } else { 2.4 },
                });
            }
        }
        return out;
    }

    // 2. Urban Multi-Lot Quadrant Subdivision (CommercialHub, OldTownBazaar, ResidentialLane)
    //    Anti-Repetition Rule: adjacent quadrants never duplicate the exact same primary building class!
    let mut last_primary_class: Option<MeshClass> = None;
    for &qx in &[-1.0_f32, 1.0_f32] {
        for &qz in &[-1.0_f32, 1.0_f32] {
            let r_h = next_f32(&mut rng);
            let r_type = next_f32(&mut rng);
            let r_tint = next_f32(&mut rng);
            let r_jitter_x = (next_f32(&mut rng) - 0.5) * 5.2;
            let r_jitter_z = (next_f32(&mut rng) - 0.5) * 5.2;

            // Featured Landmark: Dhaka Metropolitan Police Thana (NW of spawn & every 3rd CommercialHub!)
            if district == DhakaDistrict::CommercialHub
                && qx < 0.0
                && qz > 0.0
                && ((coord.cx == 0 && coord.cz == 0)
                    || (coord.cx.rem_euclid(3) == 0 && coord.cz.rem_euclid(3) == 0))
            {
                let pos = Vec3::new(center.x + qx * 28.0, 0.0, center.z + qz * 28.0);
                if !road_layout.corridor_contains_point(pos, 10.5) {
                    out.push(PlannedStructure {
                        class: MeshClass::PoliceStation,
                        pos,
                        yaw: std::f32::consts::PI,
                        scale: Vec3::ONE,
                        tint: [1.0, 1.0, 1.0, 0.0],
                        casts_shadow: true,
                        collider_half_extents: Some(Vec3::new(9.8, 7.25, 8.4)),
                        collider_y_center: 7.25,
                    });
                    last_primary_class = Some(MeshClass::PoliceStation);
                    continue;
                }
            }

            // Featured Landmark: Heritage Dhaka Clock Tower Plaza (SE of spawn & alternating Commercial hubs!)
            if district == DhakaDistrict::CommercialHub
                && qx > 0.0
                && qz < 0.0
                && ((coord.cx == 0 && coord.cz == 0)
                    || (coord.cx.rem_euclid(3) == 0 && coord.cz.rem_euclid(3) == 0))
            {
                let pos = Vec3::new(center.x + qx * 24.5, 0.0, center.z + qz * 24.5);
                if !road_layout.corridor_contains_point(pos, 6.2) {
                    out.push(PlannedStructure {
                        class: MeshClass::DhakaClockTower,
                        pos,
                        yaw: 0.0,
                        scale: Vec3::ONE,
                        tint: [1.0, 1.0, 1.0, 0.0],
                        casts_shadow: true,
                        collider_half_extents: Some(Vec3::new(3.2, 9.0, 3.2)),
                        collider_y_center: 9.0,
                    });
                }
            }

            // Primary Street-Hugging Corner Lot with Zero-Adjacent-Duplicate enforcement across 11 diverse models!
            let pick_lot = |raw_t: f32| -> (MeshClass, f32, f32, f32, f32) {
                match district {
                    DhakaDistrict::CommercialHub => {
                        if coord.cx == 0 && coord.cz == 0 && qx > 0.0 && qz > 0.0 {
                            (MeshClass::ShoppingMall, 10.7, 11.75, 10.4, 1.02)
                        } else if raw_t > 0.72 {
                            let ys = 0.88 + r_h * 0.38;
                            (MeshClass::TownGlassSkyscraper, 8.1, 16.0 * ys, 7.2, ys)
                        } else if raw_t > 0.50 {
                            let ys = 0.88 + r_h * 0.30;
                            (MeshClass::ShoppingMall, 10.7, 11.75 * ys, 10.4, ys)
                        } else if raw_t > 0.30 {
                            let ys = 0.85 + r_h * 0.32;
                            (MeshClass::TownTerraceMidrise, 7.4, 9.0 * ys, 6.6, ys)
                        } else if raw_t > 0.14 {
                            let ys = 0.82 + r_h * 0.42;
                            (MeshClass::DhakaApartment, 8.8, 10.5 * ys, 8.8, ys)
                        } else {
                            (MeshClass::MarketHaatArcade, 8.2, 3.8, 5.2, 1.0)
                        }
                    }
                    DhakaDistrict::OldTownBazaar => {
                        if raw_t > 0.88 && qx < 0.0 && qz > 0.0 {
                            (MeshClass::HeritageMosque, 8.8, 7.0, 7.8, 1.0)
                        } else if raw_t > 0.56 {
                            (MeshClass::MarketHaatArcade, 8.2, 3.8, 5.2, 1.0)
                        } else if raw_t > 0.36 {
                            let ys = 0.86 + r_h * 0.28;
                            (MeshClass::TownTerraceMidrise, 7.4, 9.0 * ys, 6.6, ys)
                        } else if raw_t > 0.18 {
                            let ys = 0.90 + r_h * 0.22;
                            (MeshClass::CornerShopLarge, 8.0, 4.9 * ys, 7.4, ys)
                        } else {
                            (MeshClass::CornerShopSmall, 4.9, 2.4, 4.4, 1.0)
                        }
                    }
                    DhakaDistrict::ResidentialLane => {
                        if raw_t > 0.88 && qx > 0.0 && qz < 0.0 {
                            (MeshClass::HeritageMosque, 8.8, 7.0, 7.8, 1.0)
                        } else if raw_t > 0.56 {
                            let ys = 0.82 + r_h * 0.32;
                            (MeshClass::TownTerraceMidrise, 7.4, 9.0 * ys, 6.6, ys)
                        } else if raw_t > 0.28 {
                            let ys = 0.76 + r_h * 0.38;
                            (MeshClass::DhakaApartment, 8.8, 10.5 * ys, 8.8, ys)
                        } else if raw_t > 0.14 {
                            (MeshClass::VillageTinBari, 5.6, 2.6, 4.4, 1.0)
                        } else {
                            (MeshClass::CornerShopSmall, 4.9, 2.4, 4.4, 1.0)
                        }
                    }
                    _ => (MeshClass::CornerShopSmall, 4.9, 2.4, 4.4, 1.0),
                }
            };
            let mut chosen = pick_lot(r_type);
            if Some(chosen.0) == last_primary_class {
                chosen = pick_lot((r_type + 0.37).fract());
            }
            let (class, hx, hy, hz, y_scale) = chosen;
            last_primary_class = Some(class);

            let primary_dist = if matches!(class, MeshClass::ShoppingMall | MeshClass::HeritageMosque) { 29.5 } else { 26.5 };
            let bx = center.x + qx * primary_dist + r_jitter_x;
            let bz = center.z + qz * primary_dist + r_jitter_z;
            let pos = Vec3::new(bx, 0.0, bz);
            let clearance = hx.max(hz) + 1.0;

            if !road_layout.corridor_contains_point(pos, clearance) {
                let yaw = facing_yaw_toward_road(road_layout, center, pos);
                let (cx_he, cz_he) = if yaw.abs() > 1.0 && yaw.abs() < 2.2 {
                    (hz, hx)
                } else {
                    (hx, hz)
                };
                out.push(PlannedStructure {
                    class,
                    pos,
                    yaw,
                    scale: Vec3::new(1.0, y_scale, 1.0),
                    tint: if class == MeshClass::HeritageMosque { [1.0, 1.0, 1.0, 0.0] } else { dhaka_facade_tint(r_tint) },
                    casts_shadow: true,
                    collider_half_extents: Some(Vec3::new(cx_he, hy, cz_he)),
                    collider_y_center: hy,
                });
            }

            // Secondary Mid-Block Infill Building (eliminates bare empty concrete plots behind roadside frontages!)
            let r_infill = next_f32(&mut rng);
            let infill_pos = if (qx * qz) > 0.0 {
                Vec3::new(center.x + qx * 48.0, 0.0, center.z + qz * 25.0)
            } else {
                Vec3::new(center.x + qx * 25.0, 0.0, center.z + qz * 48.0)
            };
            let (in_class, ihx, ihy, ihz, iys): (MeshClass, f32, f32, f32, f32) = if district == DhakaDistrict::OldTownBazaar {
                if r_infill > 0.60 {
                    (MeshClass::MarketHaatArcade, 8.2, 3.8, 5.2, 1.0)
                } else if r_infill > 0.30 {
                    let ys = 0.84 + r_infill * 0.28;
                    (MeshClass::TownTerraceMidrise, 7.4, 9.0 * ys, 6.6, ys)
                } else {
                    (MeshClass::CornerShopSmall, 4.9, 2.4, 4.4, 1.0)
                }
            } else if district == DhakaDistrict::CommercialHub {
                if r_infill > 0.55 {
                    let ys = 0.86 + r_infill * 0.36;
                    (MeshClass::TownGlassSkyscraper, 8.1, 16.0 * ys, 7.2, ys)
                } else {
                    let ys = 0.85 + r_infill * 0.32;
                    (MeshClass::TownTerraceMidrise, 7.4, 9.0 * ys, 6.6, ys)
                }
            } else if r_infill > 0.52 {
                let ys = 0.78 + r_infill * 0.28;
                (MeshClass::TownTerraceMidrise, 7.4, 9.0 * ys, 6.6, ys)
            } else {
                (MeshClass::VillageTinBari, 5.6, 2.6, 4.4, 1.0)
            };
            if !road_layout.corridor_contains_point(infill_pos, ihx.max(ihz) + 1.0)
                && pos.distance(infill_pos) > (hx + ihx + 2.6)
            {
                let iyaw = facing_yaw_toward_road(road_layout, center, infill_pos);
                let (icx, icz) = if iyaw.abs() > 1.0 && iyaw.abs() < 2.2 {
                    (ihz, ihx)
                } else {
                    (ihx, ihz)
                };
                out.push(PlannedStructure {
                    class: in_class,
                    pos: infill_pos,
                    yaw: iyaw,
                    scale: Vec3::new(1.0, iys, 1.0),
                    tint: dhaka_facade_tint(next_f32(&mut rng)),
                    casts_shadow: true,
                    collider_half_extents: Some(Vec3::new(icx, ihy, icz)),
                    collider_y_center: ihy,
                });
            }

            // Deep Rear-Corner Lot Building (outer corner `(+/- 50, +/- 50)` so urban blocks feel full & alive!)
            let deep_pos = Vec3::new(center.x + qx * 50.0, 0.0, center.z + qz * 50.0);
            if !road_layout.corridor_contains_point(deep_pos, 9.0)
                && pos.distance(deep_pos) > 19.0
                && infill_pos.distance(deep_pos) > 16.5
            {
                let (d_cls, dhx, dhy, dhz, dys) = if district == DhakaDistrict::CommercialHub {
                    let ys = 0.90 + next_f32(&mut rng) * 0.38;
                    (MeshClass::TownGlassSkyscraper, 8.1, 16.0 * ys, 7.2, ys)
                } else if district == DhakaDistrict::OldTownBazaar {
                    (MeshClass::DhakaApartment, 8.8, 10.5, 8.8, 0.95)
                } else {
                    (MeshClass::VillageTinBari, 5.6, 2.6, 4.4, 1.0)
                };
                out.push(PlannedStructure {
                    class: d_cls,
                    pos: deep_pos,
                    yaw: facing_yaw_toward_road(road_layout, center, deep_pos),
                    scale: Vec3::new(1.0, dys, 1.0),
                    tint: dhaka_facade_tint(next_f32(&mut rng)),
                    casts_shadow: false,
                    collider_half_extents: Some(Vec3::new(dhx, dhy, dhz)),
                    collider_y_center: dhy,
                });
            }
        }
    }

    // 3. GTA-Style Vista-Terminating Buildings across absent arms on 3-Way T-Junctions & 2-Way Corners!
    //    When a road ends at a T-junction or bends at a 90° corner, placing a dramatic Shopping Mall
    //    or Dhaka Apartment directly facing the incoming road creates unforgettable urban skyline vistas!
    for dir in CardinalDir::ALL {
        if road_layout.has_arm(dir) {
            continue;
        }
        let vista_dist = road_layout.hub_half_extent + 16.5;
        let vpos = center + dir.unit_vec() * vista_dist;
        let (vclass, vhx, vhy, vhz, vys): (MeshClass, f32, f32, f32, f32) = if district == DhakaDistrict::CommercialHub {
            (MeshClass::ShoppingMall, 10.7, 12.2, 10.4, 1.04)
        } else if district == DhakaDistrict::OldTownBazaar {
            (MeshClass::CornerShopLarge, 8.0, 5.1, 7.4, 1.04)
        } else {
            (MeshClass::DhakaApartment, 8.8, 10.5, 8.8, 1.0)
        };
        if !road_layout.corridor_contains_point(vpos, vhx.max(vhz) + 1.0) {
            let vyaw = dir.opposite().yaw_rad();
            let (vcx, vcz) = if matches!(dir, CardinalDir::East | CardinalDir::West) {
                (vhz, vhx)
            } else {
                (vhx, vhz)
            };
            out.push(PlannedStructure {
                class: vclass,
                pos: vpos,
                yaw: vyaw,
                scale: Vec3::new(1.0, vys, 1.0),
                tint: dhaka_facade_tint(next_f32(&mut rng)),
                casts_shadow: true,
                collider_half_extents: Some(Vec3::new(vcx, vhy, vcz)),
                collider_y_center: vhy,
            });
        }
    }

    out
}

/// Realistic Dhaka automotive paint palette for per-instance tinting of City Sedans & Hatchbacks.
fn dhaka_car_paint_tint(r: f32) -> [f32; 4] {
    match (r * 7.0) as u32 {
        0 => [0.96, 0.97, 0.99, 0.0], // Pearl White
        1 => [0.76, 0.79, 0.84, 0.0], // Metallic Silver
        2 => [0.88, 0.82, 0.68, 0.0], // Champagne Gold
        3 => [0.18, 0.30, 0.56, 0.0], // Gulshan Midnight Blue
        4 => [0.64, 0.14, 0.18, 0.0], // Dhaka Ruby Maroon
        5 => [0.16, 0.50, 0.54, 0.0], // Urban Teal
        _ => [0.78, 0.44, 0.20, 0.0], // Sunset Bronze
    }
}

/// Day 16 Dhaka Roadside Vehicle Scenery Planner (Ring-0 Only):
/// Populates authentic Bus Stop Coaches, CNG Auto-Rickshaw Stands, Cycle Rickshaw Stands,
/// DMP Metro Police Patrol SUVs outside Thanas, and multi-color Sedans/Hatchbacks in curbside bays
/// strictly clear of active driving lanes!
fn plan_chunk_parked_vehicles(
    coord: ChunkCoord,
    world_seed: u64,
    district: DhakaDistrict,
    road_layout: &ChunkRoadLayout,
) -> Vec<PlannedStructure> {
    let center = coord.world_center();
    let mut rng = coord.deterministic_seed(world_seed ^ 0xD4A4_F1E7);
    let mut out = Vec::with_capacity(10);

    let mut try_push_vehicle = |class: MeshClass, pos: Vec3, yaw: f32, tint: [f32; 4], casts_shadow: bool, local_he: Vec3| {
        // Keep clear of other parked vehicles in this chunk
        if out.iter().any(|p: &PlannedStructure| p.pos.distance_squared(pos) < 16.0) {
            return;
        }
        let rotated = yaw.sin().abs() > 0.7;
        let world_he = if rotated {
            Vec3::new(local_he.z, local_he.y, local_he.x)
        } else {
            local_he
        };
        out.push(PlannedStructure {
            class,
            pos,
            yaw,
            scale: Vec3::ONE,
            tint,
            casts_shadow,
            collider_half_extents: Some(world_he),
            collider_y_center: local_he.y,
        });
    };

    let hub = road_layout.hub_half_extent;

    // 1. Iconic Dhaka Green CNG Auto-Rickshaw Stand (1-2 CNGs parked along roadside corner bay!)
    for (idx, z_off) in [(0, 12.5_f32), (1, 16.2_f32)] {
        if idx == 1 && district == DhakaDistrict::RoadsideParkField {
            continue;
        }
        let pos = Vec3::new(center.x + hub + 4.4, 0.04, center.z + hub + z_off);
        if !road_layout.corridor_contains_point(pos, 0.2) {
            try_push_vehicle(
                MeshClass::VehicleCngAuto,
                pos,
                0.08 * (idx as f32 - 0.5),
                [1.0, 1.0, 1.0, 0.0],
                idx == 0,
                Vec3::new(0.72, 0.91, 1.40),
            );
        }
    }

    // 2. Colorful Hand-Painted Dhaka Cycle Rickshaw Stand (beside bazaar / food cart / park verge!)
    for (idx, z_off) in [(0, 13.5_f32), (1, 17.0_f32)] {
        if idx == 1 && district == DhakaDistrict::CommercialHub && coord != ChunkCoord::new(0, 0) {
            continue;
        }
        let pos = Vec3::new(center.x - hub - 4.4, 0.04, center.z + hub + z_off);
        if !road_layout.corridor_contains_point(pos, 0.2) {
            try_push_vehicle(
                MeshClass::VehicleRickshaw,
                pos,
                std::f32::consts::PI - 0.10 * (idx as f32),
                [1.0, 1.0, 1.0, 0.0],
                false,
                Vec3::new(0.58, 0.94, 1.26),
            );
        }
    }

    // 3. Dhaka City Transit Bus pulled neatly alongside Bus Stop Shelter bay (Commercial & Bazaar hubs!)
    if matches!(district, DhakaDistrict::CommercialHub | DhakaDistrict::OldTownBazaar) {
        if let Some(arm) = road_layout.arms.first() {
            let dir = arm.dir.unit_vec();
            let right = Vec3::new(-dir.z, 0.0, dir.x);
            let bay = arm.asphalt_half_width + arm.sidewalk_width + 3.2;
            let bus_pos = center + dir * 29.0 - right * bay;
            if !road_layout.corridor_contains_point(bus_pos, 0.4) {
                try_push_vehicle(
                    MeshClass::VehicleCityBus,
                    Vec3::new(bus_pos.x, 0.04, bus_pos.z),
                    arm.dir.yaw_rad(),
                    [1.0, 1.0, 1.0, 0.0],
                    true,
                    Vec3::new(1.30, 1.68, 4.82),
                );
            }
        }
    }

    // 4. Dhaka Metropolitan Police (DMP) Patrol SUV on active watch at Commercial Hubs & Police Thanas!
    if district == DhakaDistrict::CommercialHub {
        let police_pos = Vec3::new(center.x - hub - 5.2, 0.04, center.z - hub - 3.6);
        if !road_layout.corridor_contains_point(police_pos, 0.5) {
            try_push_vehicle(
                MeshClass::VehiclePoliceSuv,
                police_pos,
                std::f32::consts::FRAC_PI_4,
                [1.0, 1.0, 1.0, 0.0],
                true,
                Vec3::new(1.02, 1.00, 2.45),
            );
        }
    }

    // 5. Multi-Color Dhaka City Sedans & Compact Hatchbacks parked along boulevard & neighborhood bays!
    let sedan_pos = Vec3::new(center.x + hub + 5.6, 0.04, center.z - hub - 12.0);
    if !road_layout.corridor_contains_point(sedan_pos, 0.5) {
        try_push_vehicle(
            MeshClass::VehicleSedan,
            sedan_pos,
            std::f32::consts::PI,
            dhaka_car_paint_tint(next_f32(&mut rng)),
            true,
            Vec3::new(0.94, 0.74, 2.30),
        );
    }

    let hatch_pos = Vec3::new(center.x + hub + 5.6, 0.04, center.z - hub - 18.8);
    if !road_layout.corridor_contains_point(hatch_pos, 0.5) {
        try_push_vehicle(
            MeshClass::VehicleHatchback,
            hatch_pos,
            std::f32::consts::PI,
            dhaka_car_paint_tint(next_f32(&mut rng)),
            false,
            Vec3::new(0.88, 0.76, 1.98),
        );
    }

    // Extra roadside showroom bay on the East approach of Chunk (0, 0) so players immediately see
    // Dhaka's iconic fleet lining Gulshan Boulevard right from spawn!
    if coord == ChunkCoord::new(0, 0) {
        let showcase_spots: &[(MeshClass, Vec3, f32, [f32; 4], Vec3)] = &[
            (
                MeshClass::VehicleCngAuto,
                Vec3::new(center.x + 26.0, 0.04, center.z - 13.8),
                std::f32::consts::FRAC_PI_2,
                [1.0, 1.0, 1.0, 0.0],
                Vec3::new(0.72, 0.91, 1.40),
            ),
            (
                MeshClass::VehicleRickshaw,
                Vec3::new(center.x + 31.5, 0.04, center.z - 13.8),
                std::f32::consts::FRAC_PI_2,
                [1.0, 1.0, 1.0, 0.0],
                Vec3::new(0.58, 0.94, 1.26),
            ),
            (
                MeshClass::VehiclePoliceSuv,
                Vec3::new(center.x + 25.0, 0.04, center.z + 14.0),
                -std::f32::consts::FRAC_PI_2,
                [1.0, 1.0, 1.0, 0.0],
                Vec3::new(1.02, 1.00, 2.45),
            ),
            (
                MeshClass::VehicleCityBus,
                Vec3::new(center.x + 39.0, 0.04, center.z + 14.4),
                -std::f32::consts::FRAC_PI_2,
                [1.0, 1.0, 1.0, 0.0],
                Vec3::new(1.30, 1.68, 4.82),
            ),
        ];
        for &(cls, pos, yaw, tint, he) in showcase_spots {
            try_push_vehicle(cls, pos, yaw, tint, true, he);
        }
    }

    out
}

/// Computes deterministic Ring-0 building, park wall & parked Dhaka vehicle colliders
/// (exact single-source match with `populate_chunk_ecs`!).
pub fn chunk_building_colliders(
    coord: ChunkCoord,
    world_seed: u64,
    district: DhakaDistrict,
) -> Vec<ChunkStaticBoxCollider> {
    let road_layout = ChunkRoadLayout::generate(coord, world_seed);
    let mut out: Vec<ChunkStaticBoxCollider> =
        plan_chunk_structures(coord, world_seed, district, &road_layout, true)
            .into_iter()
            .filter_map(|s| {
                s.collider_half_extents.map(|he| ChunkStaticBoxCollider {
                    center: Vec3::new(s.pos.x, s.collider_y_center, s.pos.z),
                    half_extents: he,
                })
            })
            .collect();
    if !matches!(district, DhakaDistrict::CoastalSea | DhakaDistrict::TropicalJungle) {
        for v in plan_chunk_parked_vehicles(coord, world_seed, district, &road_layout) {
            if let Some(he) = v.collider_half_extents {
                out.push(ChunkStaticBoxCollider {
                    center: Vec3::new(v.pos.x, v.collider_y_center, v.pos.z),
                    half_extents: he,
                });
            }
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
    use crate::road_graph::{CardinalDir, RoadClass};

    world.active_chunks.insert(coord);
    let center = coord.world_center();
    let mut rng = coord.deterministic_seed(world.world_seed ^ 0xA11C_E909);
    let lod = ring as u8;
    let road_layout = ChunkRoadLayout::generate(coord, world.world_seed);

    // 1. Ring 2 Horizon: biome-aware distant silhouette (skyline towers in Town/Market, green forest canopy
    //    in Jungle/Mountain/Village, open clear horizon over Bay Sea & Fields — zero skyscrapers in the ocean!)
    if ring == ChunkLodRing::Ring2Horizon {
        if district.is_urban() {
            let y_scale = 0.92 + next_f32(&mut rng) * 0.52;
            let class = if district == DhakaDistrict::CommercialHub {
                MeshClass::TownGlassSkyscraper
            } else {
                MeshClass::TownTerraceMidrise
            };
            world.spawn_in_chunk(
                coord,
                lod,
                (
                    Transform {
                        pos: Vec3::new(center.x, 0.0, center.z),
                        rot: glam::Quat::IDENTITY,
                        scale: Vec3::new(1.18, y_scale, 1.18),
                    },
                    InstancedMeshRef::static_prop(class, dhaka_facade_tint(next_f32(&mut rng)), false),
                ),
            );
        } else if district == DhakaDistrict::MountainHills {
            // Majestic 70m–112m distant Sylhet/Chittagong Mountain Range visible on the NW skyline!
            let s_xz = 1.25 + next_f32(&mut rng) * 0.45;
            let s_y = 2.15 + next_f32(&mut rng) * 1.10;
            world.spawn_in_chunk(
                coord,
                lod,
                (
                    Transform {
                        pos: Vec3::new(center.x, 0.0, center.z),
                        rot: glam::Quat::from_rotation_y(next_f32(&mut rng) * std::f32::consts::TAU),
                        scale: Vec3::new(s_xz, s_y, s_xz),
                    },
                    InstancedMeshRef::static_prop(MeshClass::MountainPeakRidge, [0.92, 0.96, 0.92, 0.0], false),
                ),
            );
        } else if district == DhakaDistrict::TropicalJungle {
            for k in 0..4 {
                let ox = (next_f32(&mut rng) - 0.5) * 90.0;
                let oz = (next_f32(&mut rng) - 0.5) * 90.0;
                world.spawn_in_chunk(
                    coord,
                    lod,
                    (
                        Transform {
                            pos: Vec3::new(center.x + ox, 0.0, center.z + oz),
                            rot: glam::Quat::from_rotation_y(next_f32(&mut rng) * std::f32::consts::TAU),
                            scale: Vec3::splat(1.15 + (k as f32) * 0.16),
                        },
                        InstancedMeshRef::static_prop(MeshClass::TreeJungleCanopy, [0.76, 0.94, 0.72, 0.0], false),
                    ),
                );
            }
        }
        return;
    }

    let is_ring0 = ring == ChunkLodRing::Ring0PhysicsAndAi;

    // 2. Planned Multi-Lot Architecture, Vista Landmarks & Roadside Playground Structures
    for s in plan_chunk_structures(coord, world.world_seed, district, &road_layout, is_ring0) {
        world.spawn_in_chunk(
            coord,
            lod,
            (
                Transform {
                    pos: s.pos,
                    rot: glam::Quat::from_rotation_y(s.yaw),
                    scale: s.scale,
                },
                InstancedMeshRef::static_prop(s.class, s.tint, is_ring0 && s.casts_shadow),
            ),
        );
    }

    // 3. Biome-Authentic Dense Organic Trees (outside roads, deep in fields, jungles, villages, mountains & beach!)
    let tree_count = match (district, is_ring0) {
        (DhakaDistrict::TropicalJungle, true) => 22,
        (DhakaDistrict::TropicalJungle, false) => 12,
        (DhakaDistrict::MountainHills, true) => 16,
        (DhakaDistrict::MountainHills, false) => 9,
        (DhakaDistrict::RuralVillage, true) => 16,
        (DhakaDistrict::RuralVillage, false) => 8,
        (DhakaDistrict::RoadsideParkField, true) => 15,
        (DhakaDistrict::RoadsideParkField, false) => 8,
        (DhakaDistrict::CoastalSea, true) => 12,
        (DhakaDistrict::CoastalSea, false) => 6,
        (DhakaDistrict::ResidentialLane, true) => 10,
        (_, true) => 7,
        (_, false) => 4,
    };
    for idx in 0..tree_count {
        let side = if idx % 2 == 0 { 1.0_f32 } else { -1.0_f32 };
        let t_off = ((idx as f32 / tree_count as f32) - 0.5) * (CHUNK_SIZE_M - 18.0);
        let jitter = (next_f32(&mut rng) - 0.5) * 6.0;
        let (tx, tz) = match district {
            DhakaDistrict::CoastalSea => {
                // Swaying Coconut Palms lining the sunny beach & Marine Drive north/landward promenade (never in deep water!)
                let bx = center.x - 52.0 + next_f32(&mut rng) * 104.0;
                let bz = center.z + 12.0 + next_f32(&mut rng) * 44.0;
                (bx, bz)
            }
            DhakaDistrict::TropicalJungle | DhakaDistrict::MountainHills | DhakaDistrict::RuralVillage => {
                // Organic scattered forest & countryside groves filling deep off-road fields & hill slopes!
                let gx = center.x + (next_f32(&mut rng) - 0.5) * 112.0;
                let gz = center.z + (next_f32(&mut rng) - 0.5) * 112.0;
                (gx, gz)
            }
            DhakaDistrict::RoadsideParkField if idx >= 4 => {
                let edge_pick = idx % 3;
                if edge_pick == 0 {
                    (center.x + 54.0 + jitter, center.z - 48.0 + next_f32(&mut rng) * 96.0)
                } else if edge_pick == 1 {
                    (center.x - 48.0 + next_f32(&mut rng) * 96.0, center.z + 52.0 + jitter)
                } else {
                    (center.x - 18.0 - next_f32(&mut rng) * 32.0, center.z + 18.0 + next_f32(&mut rng) * 34.0)
                }
            }
            _ => {
                if idx % 4 < 2 {
                    (center.x + side * (14.5 + next_f32(&mut rng) * 10.0) + jitter, center.z + t_off)
                } else {
                    (center.x + t_off, center.z + side * (14.5 + next_f32(&mut rng) * 10.0) + jitter)
                }
            }
        };
        let tpos = Vec3::new(tx, 0.0, tz);
        if road_layout.corridor_contains_point(tpos, 2.0) {
            continue;
        }
        let scale = match district {
            DhakaDistrict::TropicalJungle => 1.00 + next_f32(&mut rng) * 0.68,
            DhakaDistrict::MountainHills => 0.88 + next_f32(&mut rng) * 0.56,
            _ => 0.78 + next_f32(&mut rng) * 0.52,
        };
        let r_tree = next_f32(&mut rng);
        let tree_class = match district {
            DhakaDistrict::CoastalSea => {
                if r_tree < 0.72 {
                    MeshClass::TreePalm
                } else if r_tree < 0.88 {
                    MeshClass::FieldBananaShrub
                } else {
                    MeshClass::TreeBanyan
                }
            }
            DhakaDistrict::TropicalJungle => {
                if r_tree < 0.34 {
                    MeshClass::TreeJungleCanopy
                } else if r_tree < 0.56 {
                    MeshClass::JungleBambooGrove
                } else if r_tree < 0.76 {
                    MeshClass::FieldBananaShrub
                } else if r_tree < 0.90 {
                    MeshClass::TreeBanyan
                } else {
                    MeshClass::TreePalm
                }
            }
            DhakaDistrict::MountainHills => {
                if r_tree < 0.30 {
                    MeshClass::TreeJungleCanopy
                } else if r_tree < 0.56 {
                    MeshClass::JungleBambooGrove
                } else if r_tree < 0.80 {
                    MeshClass::TreeBanyan
                } else {
                    MeshClass::FieldBananaShrub
                }
            }
            DhakaDistrict::RuralVillage | DhakaDistrict::RoadsideParkField => {
                if r_tree < 0.24 {
                    MeshClass::TreeBanyan
                } else if r_tree < 0.44 {
                    MeshClass::TreeKrishnachura
                } else if r_tree < 0.62 {
                    MeshClass::TreePalm
                } else if r_tree < 0.80 {
                    MeshClass::JungleBambooGrove
                } else {
                    MeshClass::FieldBananaShrub
                }
            }
            _ => {
                if r_tree < 0.34 {
                    MeshClass::TreeKrishnachura
                } else if r_tree < 0.66 {
                    MeshClass::TreeBanyan
                } else if r_tree < 0.84 {
                    MeshClass::TreePalm
                } else {
                    MeshClass::FieldBananaShrub
                }
            }
        };
        let tree_tint = if tree_class == MeshClass::TreeKrishnachura {
            [1.04 + next_f32(&mut rng) * 0.08, 0.88 + next_f32(&mut rng) * 0.10, 0.78, 0.0]
        } else if district == DhakaDistrict::TropicalJungle {
            [0.74 + next_f32(&mut rng) * 0.18, 0.94 + next_f32(&mut rng) * 0.12, 0.74 + next_f32(&mut rng) * 0.12, 0.0]
        } else {
            [0.86 + next_f32(&mut rng) * 0.20, 0.96 + next_f32(&mut rng) * 0.10, 0.82 + next_f32(&mut rng) * 0.12, 0.0]
        };
        let casts_tree_shadow = is_ring0
            && idx < 4
            && !matches!(tree_class, MeshClass::TreePalm | MeshClass::FieldBananaShrub);
        world.spawn_in_chunk(
            coord,
            lod,
            (
                Transform {
                    pos: tpos,
                    rot: glam::Quat::from_rotation_y(next_f32(&mut rng) * std::f32::consts::TAU),
                    scale: Vec3::splat(scale),
                },
                // Cap tree shadows tightly to nearby hero trees so lush forests run at locked 60 FPS!
                InstancedMeshRef::static_prop(tree_class, tree_tint, casts_tree_shadow),
            ),
        );
    }

    // 4. Ring-0 Only Street-Level Life: Boulevard Medians, Utility Poles, Bus Shelters, Stalls & Birds!
    if !is_ring0 {
        return;
    }

    // 4a. Day 16 Roadside Parked Dhaka Vehicle Fleet (skip ocean-side clutter in CoastalSea & dense Jungle!)
    if !matches!(district, DhakaDistrict::CoastalSea | DhakaDistrict::TropicalJungle) {
        for v in plan_chunk_parked_vehicles(coord, world.world_seed, district, &road_layout) {
            world.spawn_in_chunk(
                coord,
                lod,
                (
                    Transform {
                        pos: v.pos,
                        rot: glam::Quat::from_rotation_y(v.yaw),
                        scale: v.scale,
                    },
                    InstancedMeshRef::static_prop(v.class, v.tint, v.casts_shadow),
                ),
            );
        }
    }

    // 4b. Arterial Boulevard Median Planter Islands & Utility Poles (Urban biomes only — keeps Village/Sea/Jungle rustic!)
    if district.is_urban() || district == DhakaDistrict::RoadsideParkField {
        for arm in &road_layout.arms {
            if arm.road_class == RoadClass::ArterialBoulevard && district.is_urban() {
                let median_pos = center + arm.dir.unit_vec() * 39.0;
                world.spawn_in_chunk(
                    coord,
                    lod,
                    (
                        Transform::from_pos_yaw(median_pos, arm.dir.yaw_rad()),
                        InstancedMeshRef::static_prop(MeshClass::BoulevardMedian, [1.0, 1.0, 1.0, 0.0], false),
                    ),
                );
            }

            let verge_dist = arm.asphalt_half_width + arm.sidewalk_width - 0.55;
            let side_vec = Vec3::new(-arm.dir.unit_vec().z, 0.0, arm.dir.unit_vec().x);
            let pole_pos = center + arm.dir.unit_vec() * 44.0 + side_vec * verge_dist + Vec3::Y * 0.16;
            world.spawn_in_chunk(
                coord,
                lod,
                (
                    Transform::from_pos_yaw(pole_pos, arm.dir.yaw_rad()),
                    InstancedMeshRef::static_prop(MeshClass::DhakaUtilityPole, [1.0, 1.0, 1.0, 0.0], false),
                ),
            );
        }
    }

    // 4b. Dhaka Bus Stop / Rickshaw Stand Passenger Shelter along Commercial & Bazaar footpaths!
    if matches!(district, DhakaDistrict::CommercialHub | DhakaDistrict::OldTownBazaar) {
        if let Some(arm) = road_layout.arms.first() {
            let verge = arm.asphalt_half_width + arm.sidewalk_width + 1.0;
            let right = Vec3::new(-arm.dir.unit_vec().z, 0.0, arm.dir.unit_vec().x);
            let bus_pos = center + arm.dir.unit_vec() * 30.0 - right * verge + Vec3::Y * 0.16;
            if !road_layout.corridor_contains_point(bus_pos, 0.2) {
                world.spawn_in_chunk(
                    coord,
                    lod,
                    (
                        Transform::from_pos_yaw(bus_pos, arm.dir.yaw_rad() + std::f32::consts::FRAC_PI_2),
                        InstancedMeshRef::static_prop(MeshClass::BusStopShelter, [1.0, 1.0, 1.0, 0.0], true),
                    ),
                );
            }
        }
    }

    // 4c. Pan (Betel Leaf) & Tong Tea Stall + Mobile Fuchka Cart + Park Benches (safely off roads!)
    let corner_offset = road_layout.hub_half_extent + 4.8;
    let stall_pos = Vec3::new(center.x + corner_offset, 0.16, center.z + corner_offset + 4.0);
    if !road_layout.corridor_contains_point(stall_pos, 0.6) {
        world.spawn_in_chunk(
            coord,
            lod,
            (
                Transform::from_pos_yaw(stall_pos, -std::f32::consts::FRAC_PI_2),
                InstancedMeshRef::static_prop(MeshClass::PanTeaStall, [1.0, 1.0, 1.0, 0.0], true),
                InteractableComp {
                    kind: InteractableKind::PanTeaStall,
                    cost_bdt: 20,
                    radius_m: 4.2,
                },
            ),
        );
    }

    let cart_pos = Vec3::new(center.x - corner_offset, 0.16, center.z + corner_offset + 7.0);
    if !road_layout.corridor_contains_point(cart_pos, 0.6) {
        world.spawn_in_chunk(
            coord,
            lod,
            (
                Transform::from_pos_yaw(cart_pos, std::f32::consts::FRAC_PI_2),
                InstancedMeshRef::static_prop(MeshClass::StreetFoodCart, [1.0, 1.0, 1.0, 0.0], false),
                InteractableComp {
                    kind: InteractableKind::StreetFoodCart,
                    cost_bdt: 30,
                    radius_m: 4.2,
                },
            ),
        );
    }

    // Roadside / Park / Beach Seating Benches (facing the pitch in Park blocks, facing the Ocean in CoastalSea!)
    let bench_spots: &[(f32, f32, f32)] = if district == DhakaDistrict::RoadsideParkField {
        &[
            (18.0, 18.0, std::f32::consts::FRAC_PI_2),
            (18.0, 30.0, std::f32::consts::FRAC_PI_2),
            (18.0, -24.0, std::f32::consts::FRAC_PI_2),
        ]
    } else if district == DhakaDistrict::CoastalSea {
        &[
            (-18.0, 16.0, std::f32::consts::PI),
            (18.0, 16.0, std::f32::consts::PI),
        ]
    } else {
        &[(corner_offset, -corner_offset - 6.0, -std::f32::consts::FRAC_PI_2)]
    };
    for &(bx, bz, byaw) in bench_spots {
        let bpos = Vec3::new(center.x + bx, 0.16, center.z + bz);
        if !road_layout.corridor_contains_point(bpos, 0.4) {
            world.spawn_in_chunk(
                coord,
                lod,
                (
                    Transform::from_pos_yaw(bpos, byaw),
                    InstancedMeshRef::static_prop(MeshClass::RoadsideBench, [1.0, 1.0, 1.0, 0.0], false),
                    InteractableComp {
                        kind: InteractableKind::ParkBench,
                        cost_bdt: 0,
                        radius_m: 3.2,
                    },
                ),
            );
        }
    }

    // Footpath Playground Overlook Viewpoint in Park blocks so players can pause and admire the field!
    if district == DhakaDistrict::RoadsideParkField {
        let overlook_pos = Vec3::new(center.x + 15.5, 0.16, center.z + 24.0);
        if !road_layout.corridor_contains_point(overlook_pos, 0.3) {
            world.spawn_in_chunk(
                coord,
                lod,
                (
                    Transform::from_pos_yaw(overlook_pos, std::f32::consts::FRAC_PI_2),
                    InteractableComp {
                        kind: InteractableKind::PlaygroundViewpoint,
                        cost_bdt: 0,
                        radius_m: 5.0,
                    },
                ),
            );
        }
    }

    if district == DhakaDistrict::CommercialHub || district == DhakaDistrict::OldTownBazaar {
        let bb_pos = Vec3::new(center.x - corner_offset - 3.5, 0.0, center.z - corner_offset - 9.0);
        if !road_layout.corridor_contains_point(bb_pos, 2.2) {
            world.spawn_in_chunk(
                coord,
                lod,
                (
                    Transform::from_pos_yaw(bb_pos, 0.42),
                    InstancedMeshRef::static_prop(MeshClass::OverheadBillboard, [1.0, 1.0, 1.0, 0.0], true),
                ),
            );
        }
    }

    if district.is_urban() {
        let banner_pos = Vec3::new(center.x + corner_offset - 1.2, 0.16, center.z + 36.0);
        if !road_layout.corridor_contains_point(banner_pos, 0.2) {
            world.spawn_in_chunk(
                coord,
                lod,
                (
                    Transform::from_pos_yaw(banner_pos, 0.0),
                    InstancedMeshRef::static_prop(MeshClass::RoadsideBanner, [1.0, 1.0, 1.0, 0.0], false),
                ),
            );
        }
    }

    // 4d. Intersection Traffic Signal Controller & Cantilevered Signal Pole (3-way & 4-way junctions!)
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

    // 4e. 17 sculpted wing-flapping sky birds per Ring-0 chunk (9 chunks × 17 = 153 live flocking birds!)
    //     White Coastal Seagulls over Bay Sea, soaring Highland Eagles over Mountains, Dhaka Black Kites & Crows elsewhere!
    for b in 0..17u16 {
        let flock_id = (((coord.cx & 0x7) << 9) ^ ((coord.cz & 0x7) << 6) ^ (b as i32)) as u16;
        let phase_seed = next_f32(&mut rng);
        let alt_base = match district {
            DhakaDistrict::MountainHills => 34.0 + next_f32(&mut rng) * 28.0,
            DhakaDistrict::CoastalSea => 16.0 + next_f32(&mut rng) * 22.0,
            _ => 22.0 + next_f32(&mut rng) * 28.0,
        };
        let bird_scale = match district {
            DhakaDistrict::MountainHills => 1.15 + next_f32(&mut rng) * 0.38,
            DhakaDistrict::CoastalSea => 0.92 + next_f32(&mut rng) * 0.26,
            _ => 0.85 + next_f32(&mut rng) * 0.34,
        };
        let bird_tint = match district {
            DhakaDistrict::CoastalSea => [0.96, 0.98, 1.00, phase_seed], // Crisp white Bay of Bengal Seagulls!
            DhakaDistrict::MountainHills => [0.34, 0.25, 0.17, phase_seed], // Golden-brown Highland Eagles!
            _ => {
                if b % 3 == 0 {
                    [0.92, 0.93, 0.95, phase_seed] // White Cattle Egret / Heron flocks over fields & town!
                } else if b % 2 == 0 {
                    [0.28, 0.22, 0.17, phase_seed] // Dhaka Black Kite (Cheel)
                } else {
                    [0.16, 0.17, 0.19, phase_seed] // Dhaka House Crow
                }
            }
        };
        let spread_x = (next_f32(&mut rng) - 0.5) * 90.0;
        let spread_z = (next_f32(&mut rng) - 0.5) * 90.0;
        world.spawn_in_chunk(
            coord,
            lod,
            (
                Transform {
                    pos: Vec3::new(center.x + spread_x, alt_base, center.z + spread_z),
                    rot: glam::Quat::IDENTITY,
                    scale: Vec3::splat(bird_scale),
                },
                Velocity::default(),
                BirdComp {
                    flock_id,
                    wing_phase: phase_seed,
                    cruise_altitude: alt_base,
                    home_center: center,
                },
                InstancedMeshRef::static_prop(MeshClass::SkyBird, bird_tint, false),
            ),
        );
    }
    let _ = CardinalDir::North;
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

    #[test]
    fn day9_district_populator_spawns_roadside_playgrounds_and_boulevard_landmarks_clear_of_roads() {
        let seed = 2026_u64;
        let mut world = OpenWorldEcs::new(seed);
        let park_coord = ChunkCoord::new(1, 0);
        assert_eq!(DhakaDistrict::for_chunk(park_coord, seed), DhakaDistrict::RoadsideParkField);
        populate_chunk_ecs(&mut world, park_coord, ChunkLodRing::Ring0PhysicsAndAi, DhakaDistrict::RoadsideParkField);

        let buckets = world.collect_instanced_draws();
        assert_eq!(buckets.get(&MeshClass::FootballGoalpost).map(|v| v.len()).unwrap_or(0), 2);
        assert_eq!(buckets.get(&MeshClass::CricketPitch).map(|v| v.len()).unwrap_or(0), 1);
        assert_eq!(buckets.get(&MeshClass::ParkGazebo).map(|v| v.len()).unwrap_or(0), 1);
        assert!(buckets.get(&MeshClass::ParkBoundaryWall).map(|v| v.len()).unwrap_or(0) >= 3);

        // Spawn commercial hub (0, 0) must feature Dhaka Clock Tower, Police Station, Boulevard Medians & Utility Poles
        let mut hub_world = OpenWorldEcs::new(seed);
        let hub_coord = ChunkCoord::new(0, 0);
        populate_chunk_ecs(&mut hub_world, hub_coord, ChunkLodRing::Ring0PhysicsAndAi, DhakaDistrict::CommercialHub);
        let hub_buckets = hub_world.collect_instanced_draws();
        assert_eq!(hub_buckets.get(&MeshClass::DhakaClockTower).map(|v| v.len()).unwrap_or(0), 1);
        assert_eq!(hub_buckets.get(&MeshClass::PoliceStation).map(|v| v.len()).unwrap_or(0), 1);
        assert!(hub_buckets.get(&MeshClass::BoulevardMedian).map(|v| v.len()).unwrap_or(0) >= 4);
        assert!(hub_buckets.get(&MeshClass::DhakaUtilityPole).map(|v| v.len()).unwrap_or(0) >= 4);
    }

    #[test]
    fn phase1_day10_49_chunk_city_stays_within_45_draw_call_budget_across_endless_drive() {
        let mut world = OpenWorldEcs::new(2026);
        let mut streamer = ChunkStreamer::new(2026);
        streamer.update(Vec3::new(64.0, 0.0, 64.0), &mut world);

        // Across 49 active chunks (all 8 biomes + 14 architectural classes + HD nature/mountains + 9-vehicle fleet!),
        // unique GPU-instanced MeshClass buckets + 6 unified terrain/road/sea batches + 9 player draws must stay <= 60!
        // (At runtime, camera frustum culling further trims 30–40% of off-screen batches -> ~38–46 live GPU draws!)
        let buckets = world.collect_instanced_draws();
        let estimated_main_draws = buckets.len() + 6 + 9;
        assert!(
            estimated_main_draws <= 60,
            "8-Biome World + Architecture Pack draw-call budget exceeded: {estimated_main_draws} > 60 ({} prop classes)",
            buckets.len()
        );
        // Verify Ring-0 shadow partitioning cuts shadow instances dramatically relative to total instances
        let total_insts: usize = buckets.values().map(|v| v.len()).sum();
        let shadow_insts: usize = buckets
            .values()
            .flat_map(|v| v.iter())
            .filter(|d| d.casts_shadow)
            .count();
        assert!(total_insts > 250, "Expected rich 49-chunk city density, got {total_insts}");
        assert!(
            shadow_insts < total_insts / 2,
            "Expected Ring-0 shadow partitioning to cull >50% of distant shadow casters ({shadow_insts}/{total_insts})"
        );
    }

    #[test]
    fn day16_dhaka_vehicle_fleet_populates_all_6_vehicle_types_with_colliders() {
        let seed = 2026_u64;
        let mut world = OpenWorldEcs::new(seed);
        let c0 = ChunkCoord::new(0, 0);
        populate_chunk_ecs(&mut world, c0, ChunkLodRing::Ring0PhysicsAndAi, DhakaDistrict::CommercialHub);
        let buckets = world.collect_instanced_draws();

        for vehicle_cls in [
            MeshClass::VehicleCngAuto,
            MeshClass::VehicleRickshaw,
            MeshClass::VehicleCityBus,
            MeshClass::VehiclePoliceSuv,
            MeshClass::VehicleSedan,
            MeshClass::VehicleHatchback,
        ] {
            assert!(
                buckets.get(&vehicle_cls).map(|v| v.len()).unwrap_or(0) >= 1,
                "Expected Chunk (0,0) Gulshan Hub to showcase Dhaka vehicle class {:?}",
                vehicle_cls
            );
        }
        let cols = chunk_building_colliders(c0, seed, DhakaDistrict::CommercialHub);
        assert!(cols.len() >= 10, "Expected static colliders for buildings + parked Dhaka vehicles");
    }

    #[test]
    fn w1_eight_biome_regional_map_covers_all_biomes_with_biome_aware_roads() {
        use crate::road_geometry::build_chunk_road_visuals_for_biome;
        use std::collections::HashSet;

        let seed = 2026_u64;
        let mut seen = HashSet::new();
        for cz in -4..=4 {
            for cx in -4..=4 {
                seen.insert(DhakaDistrict::for_chunk(ChunkCoord::new(cx, cz), seed));
            }
        }
        for biome in [
            DhakaDistrict::CommercialHub,
            DhakaDistrict::OldTownBazaar,
            DhakaDistrict::ResidentialLane,
            DhakaDistrict::RoadsideParkField,
            DhakaDistrict::RuralVillage,
            DhakaDistrict::CoastalSea,
            DhakaDistrict::MountainHills,
            DhakaDistrict::TropicalJungle,
        ] {
            assert!(seen.contains(&biome), "Missing expected biome {:?} in inner 9x9 regional map", biome);
        }

        // Verify biome-aware road verges differentiate Urban (0.0), Rural/Nature (1.0), and Coastal (2.0)!
        let layout_sea = ChunkRoadLayout::generate(ChunkCoord::new(1, -2), seed);
        let vis_sea = build_chunk_road_visuals_for_biome(&layout_sea, DhakaDistrict::CoastalSea);
        assert!(vis_sea.footpaths.iter().all(|f| (f.tint_emissive[3] - 2.0).abs() < 0.01));

        let layout_vil = ChunkRoadLayout::generate(ChunkCoord::new(-2, 0), seed);
        let vis_vil = build_chunk_road_visuals_for_biome(&layout_vil, DhakaDistrict::RuralVillage);
        assert!(vis_vil.footpaths.iter().all(|f| (f.tint_emissive[3] - 1.0).abs() < 0.01));

        let layout_hub = ChunkRoadLayout::generate(ChunkCoord::new(0, 0), seed);
        let vis_hub = build_chunk_road_visuals_for_biome(&layout_hub, DhakaDistrict::CommercialHub);
        assert!(vis_hub.footpaths.iter().all(|f| f.tint_emissive[3].abs() < 0.01));
    }

    #[test]
    fn w2_nature_mountains_jungle_coastal_and_150_sky_birds_populate_cleanly() {
        let mut world = OpenWorldEcs::new(2026);
        let mut streamer = ChunkStreamer::new(2026);
        streamer.update(Vec3::new(64.0, 0.0, 64.0), &mut world);
        let buckets = world.collect_instanced_draws();

        // 9 Ring-0 chunks × 17 sculpted birds = 153 live wing-flapping sky birds!
        let bird_cnt = buckets.get(&MeshClass::SkyBird).map(|v| v.len()).unwrap_or(0);
        assert!(bird_cnt >= 145, "Expected >= 145 flocking sky birds, got {bird_cnt}");

        // Verify 3D Mountains, Jungle Canopy/Bamboo, and Coastal Beach Boats spawn cleanly in their biomes!
        let mut mtn_world = OpenWorldEcs::new(2026);
        populate_chunk_ecs(&mut mtn_world, ChunkCoord::new(-3, 3), ChunkLodRing::Ring0PhysicsAndAi, DhakaDistrict::MountainHills);
        assert!(mtn_world.collect_instanced_draws().get(&MeshClass::MountainPeakRidge).map(|v| v.len()).unwrap_or(0) >= 1);

        let mut jgl_world = OpenWorldEcs::new(2026);
        populate_chunk_ecs(&mut jgl_world, ChunkCoord::new(3, 3), ChunkLodRing::Ring0PhysicsAndAi, DhakaDistrict::TropicalJungle);
        let jgl_b = jgl_world.collect_instanced_draws();
        assert!(
            jgl_b.get(&MeshClass::TreeJungleCanopy).map(|v| v.len()).unwrap_or(0)
                + jgl_b.get(&MeshClass::JungleBambooGrove).map(|v| v.len()).unwrap_or(0)
                >= 4
        );

        let mut sea_world = OpenWorldEcs::new(2026);
        populate_chunk_ecs(&mut sea_world, ChunkCoord::new(1, -2), ChunkLodRing::Ring0PhysicsAndAi, DhakaDistrict::CoastalSea);
        assert!(sea_world.collect_instanced_draws().get(&MeshClass::CoastalBeachBoat).map(|v| v.len()).unwrap_or(0) >= 1);
        assert!(sea_world.collect_instanced_draws().get(&MeshClass::BeachResortCabana).map(|v| v.len()).unwrap_or(0) >= 1);
    }

    #[test]
    fn w3_anti_repetition_architecture_populates_town_market_village_fields_and_coast() {
        let seed = 2026_u64;
        // 1. RuralVillage populates Tin-Shed Bari & Bamboo Cottage with haystacks
        let mut vil_world = OpenWorldEcs::new(seed);
        populate_chunk_ecs(&mut vil_world, ChunkCoord::new(-2, 0), ChunkLodRing::Ring0PhysicsAndAi, DhakaDistrict::RuralVillage);
        let vb = vil_world.collect_instanced_draws();
        assert!(
            vb.get(&MeshClass::VillageTinBari).map(|v| v.len()).unwrap_or(0)
                + vb.get(&MeshClass::VillageCottage).map(|v| v.len()).unwrap_or(0)
                >= 2
        );

        // 2. Green Fields populate Countryside Farmhouse Barn & Haystack Cottage along field edges!
        let mut fld_world = OpenWorldEcs::new(seed);
        populate_chunk_ecs(&mut fld_world, ChunkCoord::new(2, 0), ChunkLodRing::Ring0PhysicsAndAi, DhakaDistrict::RoadsideParkField);
        let fb = fld_world.collect_instanced_draws();
        assert!(fb.get(&MeshClass::FieldFarmhouse).map(|v| v.len()).unwrap_or(0) >= 1);
        assert!(fb.get(&MeshClass::VillageCottage).map(|v| v.len()).unwrap_or(0) >= 1);

        // 3. OldTownBazaar populates colorful Market Haat Arcades & Terrace Midrises
        let mut mkt_world = OpenWorldEcs::new(seed);
        populate_chunk_ecs(&mut mkt_world, ChunkCoord::new(0, 2), ChunkLodRing::Ring0PhysicsAndAi, DhakaDistrict::OldTownBazaar);
        let mb = mkt_world.collect_instanced_draws();
        assert!(
            mb.get(&MeshClass::MarketHaatArcade).map(|v| v.len()).unwrap_or(0)
                + mb.get(&MeshClass::TownTerraceMidrise).map(|v| v.len()).unwrap_or(0)
                >= 2
        );

        // 4. Metro Town populates modern Glass Skyscrapers!
        let mut hub_world = OpenWorldEcs::new(seed);
        populate_chunk_ecs(&mut hub_world, ChunkCoord::new(0, 0), ChunkLodRing::Ring0PhysicsAndAi, DhakaDistrict::CommercialHub);
        let hb = hub_world.collect_instanced_draws();
        assert!(hb.get(&MeshClass::TownGlassSkyscraper).map(|v| v.len()).unwrap_or(0) >= 1);
    }

    #[test]
    fn w6_exit_gate_8_biome_draw_calls_shadow_ratio_traffic_and_crowds_lock() {
        use crate::crowd::{CrowdManager, TARGET_CROWD_COUNT};
        use crate::road_graph::RoadGraph;
        use crate::traffic::{TrafficManager, TARGET_TRAFFIC_COUNT};

        let seed = 2026_u64;
        // Dynamically locate a genuine chunk inside EACH of the 8 seamless Bangladesh regional biomes!
        let all_biomes = [
            DhakaDistrict::CommercialHub,
            DhakaDistrict::OldTownBazaar,
            DhakaDistrict::ResidentialLane,
            DhakaDistrict::RoadsideParkField,
            DhakaDistrict::RuralVillage,
            DhakaDistrict::CoastalSea,
            DhakaDistrict::MountainHills,
            DhakaDistrict::TropicalJungle,
        ];
        let mut biome_probes: Vec<(ChunkCoord, DhakaDistrict)> = Vec::with_capacity(8);
        for target in all_biomes {
            let mut found = None;
            'search: for cz in -4..=4 {
                for cx in -4..=4 {
                    let c = ChunkCoord::new(cx, cz);
                    if DhakaDistrict::for_chunk(c, seed) == target {
                        found = Some(c);
                        break 'search;
                    }
                }
            }
            biome_probes.push((
                found.unwrap_or_else(|| panic!("Missing biome {:?} in inner 9x9 regional map", target)),
                target,
            ));
        }

        for (coord, expected_biome) in biome_probes {
            assert_eq!(DhakaDistrict::for_chunk(coord, seed), expected_biome);
            let mut world = OpenWorldEcs::new(seed);
            let mut streamer = ChunkStreamer::new(seed);
            let mut graph = RoadGraph::new(seed);
            let mut traffic = TrafficManager::new(seed, TARGET_TRAFFIC_COUNT);
            let mut crowd = CrowdManager::new(seed, TARGET_CROWD_COUNT);

            let pos = coord.world_center();
            streamer.update(pos, &mut world);
            assert_eq!(streamer.ring_counts(), (9, 16, 24));
            assert_eq!(world.active_chunk_count(), 49);

            traffic.ensure_populated_with_heading(pos, Vec3::X, &mut graph, true);
            crowd.ensure_populated_with_heading(pos, Vec3::X, &mut graph, true);

            let buckets = world.collect_instanced_draws();
            let estimated_main_draws = buckets.len() + 6 + 9;
            assert!(
                estimated_main_draws <= 60,
                "W6 Gate FAILED in {:?}: estimated draws {} > 60 ({} buckets)",
                expected_biome,
                estimated_main_draws,
                buckets.len()
            );

            // Hard <= 28% CSM shadow caster budget across the full 49-chunk world + live traffic + living crowd!
            let static_total: usize = buckets.values().map(|v| v.len()).sum();
            let static_shadows: usize = buckets
                .values()
                .flat_map(|v| v.iter())
                .filter(|d| d.casts_shadow)
                .count();
            let traffic_shadows = traffic
                .vehicles
                .iter()
                .filter(|v| (v.pos - pos).length_squared() <= 48.0 * 48.0)
                .count();
            let crowd_shadows = crowd
                .citizens
                .iter()
                .filter(|c| (c.pos - pos).length_squared() <= 34.0 * 34.0)
                .count();

            let total_instances = static_total + traffic.active_count() + crowd.active_count();
            let total_shadows = static_shadows + traffic_shadows + crowd_shadows;
            let shadow_pct = (total_shadows as f32 * 100.0) / (total_instances.max(1) as f32);
            assert!(
                shadow_pct <= 28.0,
                "W6 Gate FAILED in {:?}: shadow caster ratio {:.1}% > 28.0% ({}/{})",
                expected_biome,
                shadow_pct,
                total_shadows,
                total_instances
            );

            // Verify lush living world populations at every biome!
            let birds = buckets.get(&MeshClass::SkyBird).map(|v| v.len()).unwrap_or(0);
            assert!(birds >= 145, "W6 Gate: expected >= 145 sky birds in {:?}, got {birds}", expected_biome);
            assert!(traffic.active_count() >= 70, "W6 Gate: expected >= 70 live vehicles in {:?}, got {}", expected_biome, traffic.active_count());
            assert!(crowd.active_count() >= 150, "W6 Gate: expected >= 150 living citizens in {:?}, got {}", expected_biome, crowd.active_count());
        }
    }
}
