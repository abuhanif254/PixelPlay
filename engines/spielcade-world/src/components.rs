//! Cache-friendly `hecs` ECS components for Spielcade Engine v3.0 open-world sandboxes.
//!
//! Designed strictly around GPU Hardware Instancing and 128m x 128m spatial chunk streaming:
//! every world entity carries a `ChunkOwner` tag (enabling leak-free O(N) chunk unloading) and
//! an `InstancedMeshRef` (enabling zero-overhead instanced batch assembly per `MeshClass`).

use glam::{Mat4, Quat, Vec3};
use hecs::Entity;

/// Side length of one square streaming world chunk in meters (128m x 128m = 16,384 m^2).
pub const CHUNK_SIZE_M: f32 = 128.0;

/// Integer 2D grid coordinate of a `128m x 128m` world chunk.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct ChunkCoord {
    pub cx: i32,
    pub cz: i32,
}

impl ChunkCoord {
    #[inline]
    pub const fn new(cx: i32, cz: i32) -> Self {
        Self { cx, cz }
    }

    #[inline]
    pub fn from_world_pos(pos: Vec3) -> Self {
        Self {
            cx: (pos.x / CHUNK_SIZE_M).floor() as i32,
            cz: (pos.z / CHUNK_SIZE_M).floor() as i32,
        }
    }

    /// World-space center `(x, 0.0, z)` of this chunk.
    #[inline]
    pub fn world_center(&self) -> Vec3 {
        Vec3::new(
            (self.cx as f32 + 0.5) * CHUNK_SIZE_M,
            0.0,
            (self.cz as f32 + 0.5) * CHUNK_SIZE_M,
        )
    }

    /// World-space minimum corner `(x_min, 0.0, z_min)`.
    #[inline]
    pub fn world_origin(&self) -> Vec3 {
        Vec3::new((self.cx as f32) * CHUNK_SIZE_M, 0.0, (self.cz as f32) * CHUNK_SIZE_M)
    }

    /// Chebyshev ring distance (`0` = same chunk, `1` = 3x3 Ring 0, `2` = 5x5 Ring 1, `3` = 7x7 Ring 2).
    #[inline]
    pub fn ring_distance(&self, other: Self) -> i32 {
        (self.cx - other.cx).abs().max((self.cz - other.cz).abs())
    }

    /// Deterministic 64-bit splitmix hash seed for procedural roads, districts, and props inside this chunk.
    #[inline]
    pub fn deterministic_seed(&self, world_seed: u64) -> u64 {
        let mut z = world_seed
            ^ ((self.cx as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
            ^ ((self.cz as i64 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9));
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// World-space position, orientation, and non-uniform scale.
#[derive(Copy, Clone, Debug)]
pub struct Transform {
    pub pos: Vec3,
    pub rot: Quat,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            pos: Vec3::ZERO,
            rot: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}

impl Transform {
    #[inline]
    pub fn from_pos(pos: Vec3) -> Self {
        Self {
            pos,
            rot: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }

    #[inline]
    pub fn from_pos_yaw(pos: Vec3, yaw_rad: f32) -> Self {
        Self {
            pos,
            rot: Quat::from_rotation_y(yaw_rad),
            scale: Vec3::ONE,
        }
    }

    #[inline]
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rot, self.pos)
    }
}

/// Linear & yaw velocity component for vehicles, pedestrians, and birds.
#[derive(Copy, Clone, Debug, Default)]
pub struct Velocity {
    pub linear: Vec3,
    pub angular_yaw: f32,
}

/// Tags an ECS entity as belonging to a streaming chunk for leak-free despawning.
#[derive(Copy, Clone, Debug)]
pub struct ChunkOwner {
    pub coord: ChunkCoord,
    /// `0` = Ring 0 (full physics + AI), `1` = Ring 1 (visuals), `2` = Ring 2 (horizon impostors).
    pub lod_ring: u8,
}

/// Stable GPU instancing bucket identifier mapped to Blender `.glb` mesh slots.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum MeshClass {
    // Dhaka Architecture
    DhakaApartment = 0,
    ShoppingMall = 1,
    CornerShopLarge = 2,
    CornerShopSmall = 3,
    PoliceStation = 4,
    DhakaClockTower = 5,
    TownGlassSkyscraper = 6,
    TownTerraceMidrise = 7,
    MarketHaatArcade = 8,
    HeritageMosque = 9,
    VillageTinBari = 49,
    VillageCottage = 50,
    FieldFarmhouse = 51,
    BeachResortCabana = 52,
    // Dhaka Street Life, Parks & Nature
    PanTeaStall = 10,
    StreetFoodCart = 11,
    RoadsideBanner = 12,
    OverheadBillboard = 13,
    RoadsideBench = 14,
    TrafficSignal = 15,
    StreetLamp = 16,
    TreeKrishnachura = 20,
    TreeBanyan = 21,
    TreePalm = 22,
    FootballGoalpost = 23,
    CricketPitch = 24,
    ParkBoundaryWall = 25,
    ParkGazebo = 26,
    BoulevardMedian = 27,
    DhakaUtilityPole = 28,
    BusStopShelter = 29,
    TreeJungleCanopy = 44,
    JungleBambooGrove = 45,
    FieldBananaShrub = 46,
    MountainPeakRidge = 47,
    CoastalBeachBoat = 48,
    // Vehicles
    VehicleSupercar = 30,
    VehicleSedan = 31,
    VehicleHatchback = 32,
    VehicleCngAuto = 33,
    VehicleRickshaw = 34,
    VehicleCityBus = 35,
    VehiclePoliceSuv = 36,
    VehicleBicycle = 37,
    VehicleMotorbike = 38,
    VehicleMicrobus = 39,
    // Characters & Wildlife (GPU-Animated)
    CharacterPlayer = 40,
    NpcAdult = 41,
    NpcKid = 42,
    SkyBird = 43,
    CitizenUrbanWalker = 53,
    CitizenTraditionalLocal = 54,
    CitizenMarketVendor = 55,
    CitizenFieldYouth = 56,
}

/// GPU Hardware Instancing descriptor attached to every renderable world entity.
#[derive(Copy, Clone, Debug)]
pub struct InstancedMeshRef {
    pub mesh_class: MeshClass,
    /// RGB base tint + A emissive intensity (`InstanceRaw.tint_emissive`).
    pub tint_emissive: [f32; 4],
    pub casts_shadow: bool,
    /// GPU Vertex Animation Texture (VAT) clip index (`0=Idle, 1=Walk, 2=Talk, 3=Play, 4=Run`).
    pub anim_clip: u8,
    /// Normalized animation phase `[0.0..1.0]` stepped smoothly per frame.
    pub anim_phase: f32,
}

impl InstancedMeshRef {
    #[inline]
    pub fn static_prop(mesh_class: MeshClass, tint_emissive: [f32; 4], casts_shadow: bool) -> Self {
        Self {
            mesh_class,
            tint_emissive,
            casts_shadow,
            anim_clip: 0,
            anim_phase: 0.0,
        }
    }
}

/// Archetype of a drivable or AI-controlled vehicle on Dhaka streets.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum VehicleKind {
    PlayerSupercar,
    CitySedan,
    Hatchback,
    CngAuto,
    CycleRickshaw,
    CityBus,
    PoliceSuv,
    Bicycle,
    Motorbike,
    Microbus,
}

/// ECS component representing any vehicle (player-owned, traffic NPC, parked, or police).
#[derive(Copy, Clone, Debug)]
pub struct VehicleComp {
    pub kind: VehicleKind,
    pub engine_running: bool,
    pub occupied_by_player: bool,
    pub speed_ms: f32,
    pub target_speed_ms: f32,
    pub wheel_spin_rad: f32,
    pub steer_rad: f32,
    pub road_lane_id: u32,
    pub s_on_lane: f32,
    pub siren_active: bool,
    pub horn_timer: f32,
}

impl VehicleComp {
    pub fn parked_player_supercar() -> Self {
        Self {
            kind: VehicleKind::PlayerSupercar,
            engine_running: true,
            occupied_by_player: true,
            speed_ms: 0.0,
            target_speed_ms: 0.0,
            wheel_spin_rad: 0.0,
            steer_rad: 0.0,
            road_lane_id: 0,
            s_on_lane: 0.0,
            siren_active: false,
            horn_timer: 0.0,
        }
    }
}

/// Social role for living Dhaka pedestrian crowd entities.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NpcRole {
    Stroller,
    Shopkeeper,
    StallCustomer,
    PlaygroundKid,
    PoliceOfficer,
}

/// Real-time AI behavior state mapped directly to GPU VAT animation clips.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum NpcBehaviorState {
    Idle,
    Walking,
    Talking,
    PlayingSport,
    Sitting,
    Panicking,
    Arresting,
}

impl NpcBehaviorState {
    #[inline]
    pub const fn vat_clip_index(self) -> u8 {
        match self {
            Self::Idle | Self::Sitting => 0,
            Self::Walking => 1,
            Self::Talking => 2,
            Self::PlayingSport => 3,
            Self::Panicking | Self::Arresting => 4,
        }
    }
}

/// Living pedestrian crowd entity component.
#[derive(Copy, Clone, Debug)]
pub struct NpcComp {
    pub role: NpcRole,
    pub state: NpcBehaviorState,
    pub target_pos: Vec3,
    pub walk_speed: f32,
    pub social_timer: f32,
    pub partner: Option<Entity>,
}

/// Police pursuit state machine component attached to Police Patrol SUVs and officers.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PoliceState {
    Patrolling,
    Responding,
    Pursuing,
    Roadblock,
    Arresting,
}

#[derive(Copy, Clone, Debug)]
pub struct PoliceComp {
    pub state: PoliceState,
    pub siren_phase: f32,
    pub arrest_progress: f32,
    pub last_known_target: Vec3,
}

/// Flocking sky wildlife (Dhaka crows & black kites).
#[derive(Copy, Clone, Debug)]
pub struct BirdComp {
    pub flock_id: u16,
    pub wing_phase: f32,
    pub cruise_altitude: f32,
    pub home_center: Vec3,
}

/// Street-level point of interest that the on-foot player can interact with (`Press E`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum InteractableKind {
    PanTeaStall,
    StreetFoodCart,
    ParkBench,
    PlaygroundViewpoint,
    ShoppingMall,
    PoliceStation,
    ParkedVehicle,
}

#[derive(Copy, Clone, Debug)]
pub struct InteractableComp {
    pub kind: InteractableKind,
    pub cost_bdt: u32,
    pub radius_m: f32,
}

/// Traffic light signal controller for 3-way & 4-way Dhaka intersections.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SignalPhase {
    NorthSouthGreen,
    NorthSouthYellow,
    EastWestGreen,
    EastWestYellow,
}

#[derive(Copy, Clone, Debug)]
pub struct TrafficSignalComp {
    pub intersection_id: u32,
    pub phase: SignalPhase,
    pub timer_sec: f32,
}
