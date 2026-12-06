//! `OpenWorldEcs` — Central `hecs` Entity-Component-System World & Chunk Entity Tracker.

use std::collections::{HashMap, HashSet};

use glam::Vec3;
use hecs::{DynamicBundle, Entity, World};

use crate::components::{
    BirdComp, ChunkCoord, ChunkOwner, InstancedMeshRef, MeshClass, NpcComp, SignalPhase,
    TrafficSignalComp, Transform, Velocity,
};
use crate::player::PlayerProfile;
use crate::weather::{WeatherSystem, WorldClock};

/// Compact per-instance render payload extracted directly from the `hecs` ECS world.
#[derive(Copy, Clone, Debug)]
pub struct EcsInstanceDraw {
    pub model: glam::Mat4,
    pub tint_emissive: [f32; 4],
    pub casts_shadow: bool,
    pub anim_clip: u8,
    pub anim_phase: f32,
}

/// Core open-world simulation state backed by `hecs::World`.
pub struct OpenWorldEcs {
    pub world_seed: u64,
    pub ecs: World,
    pub clock: WorldClock,
    pub weather: WeatherSystem,
    pub player: PlayerProfile,
    pub active_chunks: HashSet<ChunkCoord>,
    pub elapsed_sec: f32,
}

impl OpenWorldEcs {
    pub fn new(world_seed: u64) -> Self {
        Self {
            world_seed,
            ecs: World::new(),
            clock: WorldClock::default(),
            weather: WeatherSystem::default(),
            player: PlayerProfile::default(),
            active_chunks: HashSet::with_capacity(64),
            elapsed_sec: 0.0,
        }
    }

    /// Spawns any bundle of components tagged with a `ChunkOwner` so unloading the chunk frees it cleanly.
    pub fn spawn_in_chunk(&mut self, coord: ChunkCoord, lod_ring: u8, bundle: impl DynamicBundle) -> Entity {
        self.active_chunks.insert(coord);
        let entity = self.ecs.spawn(bundle);
        let _ = self.ecs.insert_one(entity, ChunkOwner { coord, lod_ring });
        entity
    }

    /// Despawns every entity owned by `coord` with zero leaked handles.
    pub fn unload_chunk(&mut self, coord: ChunkCoord) -> usize {
        let to_remove: Vec<Entity> = self
            .ecs
            .query::<&ChunkOwner>()
            .iter()
            .filter_map(|(e, owner)| if owner.coord == coord { Some(e) } else { None })
            .collect();
        let count = to_remove.len();
        for e in to_remove {
            let _ = self.ecs.despawn(e);
        }
        self.active_chunks.remove(&coord);
        count
    }

    #[inline]
    pub fn entity_count(&self) -> u32 {
        self.ecs.len()
    }

    #[inline]
    pub fn active_chunk_count(&self) -> usize {
        self.active_chunks.len()
    }

    /// Advances world clock, weather, traffic signals, birds, and crowd animation phases cleanly.
    pub fn tick_ambient_systems(&mut self, dt: f32) {
        self.elapsed_sec += dt;
        self.clock.tick(dt);
        self.weather.tick(dt);

        // 1. Advance intersection traffic light timers (10s Green, 2.5s Yellow)
        for (_e, sig) in self.ecs.query_mut::<&mut TrafficSignalComp>() {
            sig.timer_sec += dt;
            let limit = match sig.phase {
                SignalPhase::NorthSouthGreen | SignalPhase::EastWestGreen => 10.0,
                SignalPhase::NorthSouthYellow | SignalPhase::EastWestYellow => 2.5,
            };
            if sig.timer_sec >= limit {
                sig.timer_sec = 0.0;
                sig.phase = match sig.phase {
                    SignalPhase::NorthSouthGreen => SignalPhase::NorthSouthYellow,
                    SignalPhase::NorthSouthYellow => SignalPhase::EastWestGreen,
                    SignalPhase::EastWestGreen => SignalPhase::EastWestYellow,
                    SignalPhase::EastWestYellow => SignalPhase::NorthSouthGreen,
                };
            }
        }

        // 2. Step VAT animation phase for living NPCs
        for (_e, (npc, mesh)) in self.ecs.query_mut::<(&NpcComp, &mut InstancedMeshRef)>() {
            mesh.anim_clip = npc.state.vat_clip_index();
            let rate = match npc.state {
                crate::components::NpcBehaviorState::Walking => 1.05,
                crate::components::NpcBehaviorState::Panicking
                | crate::components::NpcBehaviorState::Arresting => 1.9,
                crate::components::NpcBehaviorState::PlayingSport => 1.35,
                _ => 0.45,
            };
            mesh.anim_phase = (mesh.anim_phase + dt * rate).fract();
        }

        // 3. Step 150+ circling & soaring sky bird flocks with realistic banking turns & GPU wingbeat seeds!
        let t = self.elapsed_sec;
        for (_e, (bird, xform, vel, mesh)) in
            self.ecs.query_mut::<(&mut BirdComp, &mut Transform, &mut Velocity, &mut InstancedMeshRef)>()
        {
            let fid = bird.flock_id as f32;
            let flock_grp = (bird.flock_id / 5) as f32;
            let member_idx = (bird.flock_id % 5) as f32;
            let speed_rate = 0.22 + (flock_grp.sin() * 0.5 + 0.5) * 0.14;
            let cw = if (bird.flock_id & 1) == 0 { 1.0_f32 } else { -1.0_f32 };
            let ang = t * speed_rate * cw + flock_grp * 1.7 + member_idx * 0.26;
            let radius = 24.0 + ((bird.flock_id % 7) as f32) * 7.5;
            // Subtle elliptical figure-8 thermal drift so flocks weave naturally across the whole sky!
            let rx = ang.cos() * radius + (ang * 0.5 + flock_grp).sin() * 10.0;
            let rz = ang.sin() * (radius * 0.86) + (ang * 0.5 - flock_grp).cos() * 8.0;
            let ry = bird.cruise_altitude
                + (ang * 1.5 + member_idx).sin() * 3.2
                + (t * 0.35 + fid).cos() * 1.4;
            let target = bird.home_center + Vec3::new(rx, ry, rz);
            let dir = (target - xform.pos).normalize_or_zero();
            let cruise_v = 10.5 + (member_idx * 0.85);
            vel.linear = dir * cruise_v;
            xform.pos += vel.linear * dt;
            if dir.length_squared() > 0.01 {
                let yaw = dir.x.atan2(dir.z);
                let pitch = (-dir.y * 0.45).clamp(-0.35, 0.35);
                let bank = cw * 0.26; // Natural aerodynamic banking roll into circular thermals!
                xform.rot = glam::Quat::from_rotation_y(yaw)
                    * glam::Quat::from_rotation_x(pitch)
                    * glam::Quat::from_rotation_z(bank);
            }
            // Keep stable per-bird wingbeat phase seed in `tint_emissive[3]` for zero-CPU Mode 15.0 GPU flapping!
            mesh.anim_phase = bird.wing_phase;
            mesh.tint_emissive[3] = bird.wing_phase;
        }
    }

    /// Groups all renderable ECS entities by `MeshClass` for 1-draw-call GPU Hardware Instancing.
    pub fn collect_instanced_draws(&self) -> HashMap<MeshClass, Vec<EcsInstanceDraw>> {
        let mut buckets: HashMap<MeshClass, Vec<EcsInstanceDraw>> = HashMap::new();
        for (_e, (xform, mesh)) in self.ecs.query::<(&Transform, &InstancedMeshRef)>().iter() {
            buckets.entry(mesh.mesh_class).or_default().push(EcsInstanceDraw {
                model: xform.matrix(),
                tint_emissive: mesh.tint_emissive,
                casts_shadow: mesh.casts_shadow,
                anim_clip: mesh.anim_clip,
                anim_phase: mesh.anim_phase,
            });
        }
        buckets
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::{InteractableComp, InteractableKind, NpcBehaviorState, NpcRole, VehicleComp};
    use crate::player::{PlayerMode, RadioStation};

    #[test]
    fn chunk_coords_map_world_positions_and_deterministic_seeds() {
        assert_eq!(ChunkCoord::from_world_pos(Vec3::new(0.0, 0.0, 0.0)), ChunkCoord::new(0, 0));
        assert_eq!(ChunkCoord::from_world_pos(Vec3::new(127.9, 0.0, -0.1)), ChunkCoord::new(0, -1));
        assert_eq!(ChunkCoord::from_world_pos(Vec3::new(-128.5, 0.0, 256.2)), ChunkCoord::new(-2, 2));
        assert_eq!(ChunkCoord::new(0, 0).ring_distance(ChunkCoord::new(2, -1)), 2);

        let s1 = ChunkCoord::new(3, -4).deterministic_seed(42);
        let s2 = ChunkCoord::new(3, -4).deterministic_seed(42);
        let s3 = ChunkCoord::new(3, -5).deterministic_seed(42);
        assert_eq!(s1, s2);
        assert_ne!(s1, s3);
    }

    #[test]
    fn ecs_spawns_groups_for_gpu_instancing_and_unloads_chunks_without_leaks() {
        let mut world = OpenWorldEcs::new(2026);
        let c0 = ChunkCoord::new(0, 0);
        let c1 = ChunkCoord::new(1, 0);

        // Spawn Dhaka buildings, Pan stall, trees, NPC, and player vehicle across 2 chunks
        for i in 0..8 {
            world.spawn_in_chunk(
                c0,
                0,
                (
                    Transform::from_pos(Vec3::new(i as f32 * 10.0, 0.0, 12.0)),
                    InstancedMeshRef::static_prop(MeshClass::DhakaApartment, [1.0, 1.0, 1.0, 0.0], true),
                ),
            );
        }
        world.spawn_in_chunk(
            c0,
            0,
            (
                Transform::from_pos(Vec3::new(14.0, 0.0, 8.0)),
                InstancedMeshRef::static_prop(MeshClass::PanTeaStall, [1.0, 0.9, 0.8, 0.2], true),
                InteractableComp {
                    kind: InteractableKind::PanTeaStall,
                    cost_bdt: 20,
                    radius_m: 3.5,
                },
            ),
        );
        world.spawn_in_chunk(
            c1,
            1,
            (
                Transform::from_pos(Vec3::new(140.0, 0.0, 10.0)),
                InstancedMeshRef::static_prop(MeshClass::TreeKrishnachura, [1.0, 1.0, 1.0, 0.0], false),
                NpcComp {
                    role: NpcRole::PlaygroundKid,
                    state: NpcBehaviorState::PlayingSport,
                    target_pos: Vec3::new(145.0, 0.0, 12.0),
                    walk_speed: 3.2,
                    social_timer: 0.0,
                    partner: None,
                },
            ),
        );
        let car_e = world.ecs.spawn((
            Transform::from_pos(Vec3::new(0.0, 0.3, 0.0)),
            VehicleComp::parked_player_supercar(),
            InstancedMeshRef::static_prop(MeshClass::VehicleSupercar, [0.88, 0.05, 0.06, 0.0], true),
        ));
        world.player.mode = PlayerMode::Driving {
            vehicle: car_e,
            engine_running: true,
        };

        assert_eq!(world.entity_count(), 11);
        assert_eq!(world.active_chunk_count(), 2);

        let buckets = world.collect_instanced_draws();
        assert_eq!(buckets[&MeshClass::DhakaApartment].len(), 8);
        assert_eq!(buckets[&MeshClass::PanTeaStall].len(), 1);
        assert_eq!(buckets[&MeshClass::VehicleSupercar].len(), 1);

        // Unloading chunk c0 must cleanly remove all 9 c0 entities while preserving c1 + player car
        let removed = world.unload_chunk(c0);
        assert_eq!(removed, 9);
        assert_eq!(world.entity_count(), 2);
        assert_eq!(world.active_chunk_count(), 1);
    }

    #[test]
    fn player_wanted_radio_and_weather_cycles_advance_deterministically() {
        let mut world = OpenWorldEcs::new(99);
        assert_eq!(world.player.radio, RadioStation::DhakaLoFi);
        world.player.radio = world.player.radio.next();
        assert_eq!(world.player.radio, RadioStation::BengalFolk);

        world.player.wanted.add_infraction(120.0, 500);
        assert_eq!(world.player.wanted.stars, 2);
        assert_eq!(world.player.wanted.fine_bdt, 500);

        // Evade police line-of-sight -> heat cools down cleanly to 0 stars
        for _ in 0..300 {
            world.player.wanted.tick(false, 0.1);
        }
        assert_eq!(world.player.wanted.stars, 0);
        assert_eq!(world.player.wanted.fine_bdt, 0);

        // Advance weather & celestial clock
        let start_hr = world.clock.time_of_day_hours;
        for _ in 0..120 {
            world.tick_ambient_systems(1.0);
        }
        assert!(world.clock.time_of_day_hours > start_hr);
    }
}
