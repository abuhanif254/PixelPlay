//! Spielcade Engine v3.0 — Open-World Sandbox Core (`spielcade-world`)
//!
//! Powered by `hecs` ECS for ultra-compact WASM delivery and cache-coherent 60 FPS open-world
//! simulation across 128m x 128m spatial chunks, road networks, traffic/police AI, living crowds,
//! sky wildlife, and real-time day/night weather.

pub mod camera;
pub mod chunk;
pub mod components;
pub mod crowd;
pub mod interact;
pub mod player;
pub mod road_geometry;
pub mod road_graph;
pub mod traffic;
pub mod weather;
pub mod world;

pub use camera::{
    CameraRigInput, CameraRigOutput, CinemaCameraRig, DrivingCamMode, OnFootCamMode,
    DRIVING_ORBIT_RECENTER_DELAY_SEC, MAX_ON_FOOT_PITCH_RAD, MIN_ON_FOOT_PITCH_RAD,
    MODE_TRANSITION_DURATION_SEC,
};
pub use chunk::{
    chunk_building_colliders, populate_chunk_ecs, ChunkLodRing, ChunkStaticBoxCollider,
    ChunkStreamer, ChunkStreamingDelta, DhakaDistrict, RING0_RADIUS, RING1_RADIUS, RING2_RADIUS,
};
pub use components::{
    BirdComp, ChunkCoord, ChunkOwner, InteractableComp, InteractableKind, InstancedMeshRef,
    MeshClass, NpcBehaviorState, NpcComp, NpcRole, PoliceComp, PoliceState, SignalPhase,
    TrafficSignalComp, Transform, VehicleComp, VehicleKind, Velocity, CHUNK_SIZE_M,
};
pub use crowd::{
    dhaka_citizen_garment_palette, CitizenActivity, CitizenArchetype, CrowdManager, LivingCitizen,
    CITIZEN_CAR_AVOID_RADIUS_M, CROWD_DESPAWN_RADIUS_M, TARGET_CROWD_COUNT,
};
pub use interact::{
    execute_interaction, find_nearest_interactable, InteractionOutcome, NearbyInteractable,
};
pub use player::{
    PlayerMode, PlayerProfile, RadioStation, WantedState, ENTER_ANIM_DURATION_SEC,
    ENTER_VEHICLE_RADIUS_M, EXIT_ANIM_DURATION_SEC, MAX_EXIT_SPEED_KMH,
};
pub use road_geometry::{
    build_chunk_road_physics, build_chunk_road_visuals, build_chunk_road_visuals_for_biome,
    ChunkRoadPhysicsMesh, ChunkRoadVisuals, RoadSurfaceKind, RoadVisualInstance, CURB_BEVEL_W,
    FOOTPATH_TOP_Y, MARKING_DECAL_Y, ROAD_ASPHALT_Y,
};
pub use road_graph::{
    edge_road_class, find_chunk_path_astar, traffic_lateral_vec, CardinalDir, ChunkRoadLayout,
    CrosswalkZone, IntersectionKind, LaneSpline, RoadArm, RoadClass, RoadGraph, SignalAxis,
    CROSSWALK_DEPTH_M, DRIVE_ON_LEFT,
};
pub use traffic::{
    idm_acceleration, lane_stop_line_s, TrafficManager, TrafficVehicle, TARGET_TRAFFIC_COUNT,
    TRAFFIC_DESPAWN_RADIUS_M, TRAFFIC_MIN_SPAWN_DIST_M,
};
pub use weather::{WeatherKind, WeatherSystem, WorldClock};
pub use world::{EcsInstanceDraw, OpenWorldEcs};
