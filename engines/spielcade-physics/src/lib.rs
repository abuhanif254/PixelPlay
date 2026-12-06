pub mod character;
pub mod surface;
pub mod vehicle;
pub mod world;

pub use character::{CharacterConfig, CharacterControllerRig, CharacterStepResult};
pub use surface::{SurfaceMaterial, SurfaceProperties};
pub use vehicle::{VehicleConfig, VehicleRig, VehicleTelemetry, WheelVisualState};
pub use world::{DynamicPropHandle, ImpactEvent, PhysicsWorld, RaycastHit, PHYSICS_FIXED_DT};
