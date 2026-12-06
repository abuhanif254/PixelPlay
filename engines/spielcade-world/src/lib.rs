//! Spielcade Engine v3.0 — Open-World Sandbox Core (`spielcade-world`)
//!
//! Powered by `hecs` ECS for ultra-compact WASM delivery and cache-coherent 60 FPS open-world
//! simulation across 128m x 128m spatial chunks, road networks, traffic/police AI, living crowds,
//! sky wildlife, and real-time day/night weather.

pub mod chunk;
pub mod components;
pub mod player;
pub mod weather;
pub mod world;

pub use chunk::{
    chunk_building_colliders, populate_chunk_ecs, ChunkLodRing, ChunkStaticBoxCollider,
    ChunkStreamer, ChunkStreamingDelta, DhakaDistrict, RING0_RADIUS, RING1_RADIUS, RING2_RADIUS,
};
pub use components::{
    BirdComp, ChunkCoord, ChunkOwner, InteractableComp, InteractableKind, InstancedMeshRef,
    MeshClass, NpcBehaviorState, NpcComp, NpcRole, PoliceComp, PoliceState, SignalPhase,
    TrafficSignalComp, Transform, VehicleComp, VehicleKind, Velocity, CHUNK_SIZE_M,
};
pub use player::{PlayerMode, PlayerProfile, RadioStation, WantedState};
pub use weather::{WeatherKind, WeatherSystem, WorldClock};
pub use world::{EcsInstanceDraw, OpenWorldEcs};
