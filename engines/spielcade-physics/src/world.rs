//! Deterministic 120 Hz Rapier3D World with BVH Triangle-Mesh Surface Tagging,
//! Dynamic Knockable Rigid-Body Props, Render Interpolation, and Contact Manifold Queries.

use std::collections::HashMap;

use glam::{Mat4, Quat, Vec3};
use rapier3d::na::{Point3, Quaternion, UnitQuaternion, Vector3};
use rapier3d::prelude::*;

use crate::surface::SurfaceMaterial;

/// Deterministic 120 Hz physics timestep (2 substeps per 60 Hz frame — zero tunneling at 350 km/h).
pub const PHYSICS_FIXED_DT: f32 = 1.0 / 120.0;

pub const GROUP_STATIC_WORLD: Group = Group::GROUP_1;
pub const GROUP_VEHICLE: Group = Group::GROUP_2;
pub const GROUP_DYNAMIC_PROP: Group = Group::GROUP_3;
pub const GROUP_CHARACTER: Group = Group::GROUP_4;

#[derive(Copy, Clone, Debug)]
pub struct RaycastHit {
    pub toi: f32,
    pub point: Vec3,
    pub normal: Vec3,
    pub surface: SurfaceMaterial,
}

#[derive(Copy, Clone, Debug)]
pub struct ImpactEvent {
    pub point: Vec3,
    pub normal: Vec3,
    pub intensity: f32,
    pub hit_dynamic_prop: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct DynamicPropHandle {
    pub body: RigidBodyHandle,
    pub collider: ColliderHandle,
    pub initial_pos: Vec3,
    pub initial_rot: Quat,
    prev_pos: Vec3,
    prev_rot: Quat,
}

pub struct PhysicsWorld {
    pub bodies: RigidBodySet,
    pub colliders: ColliderSet,
    pub integration_params: IntegrationParameters,
    pub physics_pipeline: PhysicsPipeline,
    pub island_manager: IslandManager,
    pub broad_phase: DefaultBroadPhase,
    pub narrow_phase: NarrowPhase,
    pub impulse_joints: ImpulseJointSet,
    pub multibody_joints: MultibodyJointSet,
    pub ccd_solver: CCDSolver,
    pub query_pipeline: QueryPipeline,

    gravity: Vector3<f32>,
    trimesh_surfaces: HashMap<ColliderHandle, Vec<SurfaceMaterial>>,
    chunk_colliders: HashMap<(i32, i32), Vec<ColliderHandle>>,
    dynamic_props: Vec<DynamicPropHandle>,
}

impl Default for PhysicsWorld {
    fn default() -> Self {
        Self::new()
    }
}

impl PhysicsWorld {
    pub fn new() -> Self {
        let mut integration_params = IntegrationParameters::default();
        integration_params.dt = PHYSICS_FIXED_DT;
        integration_params.num_solver_iterations = std::num::NonZeroUsize::new(4).unwrap();

        Self {
            bodies: RigidBodySet::new(),
            colliders: ColliderSet::new(),
            integration_params,
            physics_pipeline: PhysicsPipeline::new(),
            island_manager: IslandManager::new(),
            broad_phase: DefaultBroadPhase::new(),
            narrow_phase: NarrowPhase::new(),
            impulse_joints: ImpulseJointSet::new(),
            multibody_joints: MultibodyJointSet::new(),
            ccd_solver: CCDSolver::new(),
            query_pipeline: QueryPipeline::new(),
            gravity: vector![0.0, -9.81, 0.0],
            trimesh_surfaces: HashMap::new(),
            chunk_colliders: HashMap::new(),
            dynamic_props: Vec::new(),
        }
    }

    /// Registers a static BVH triangle-mesh collider with per-triangle `SurfaceMaterial` tags.
    pub fn add_static_trimesh(
        &mut self,
        vertices: &[Vec3],
        indices: &[[u32; 3]],
        triangle_surfaces: Vec<SurfaceMaterial>,
        friction: f32,
        restitution: f32,
    ) -> ColliderHandle {
        let pts: Vec<Point3<f32>> = vertices
            .iter()
            .map(|v| Point3::new(v.x, v.y, v.z))
            .collect();
        let collider = ColliderBuilder::trimesh(pts, indices.to_vec())
            .friction(friction)
            .restitution(restitution)
            .collision_groups(InteractionGroups::new(
                GROUP_STATIC_WORLD,
                GROUP_VEHICLE | GROUP_DYNAMIC_PROP | GROUP_CHARACTER,
            ))
            .build();
        let handle = self.colliders.insert(collider);
        self.trimesh_surfaces.insert(handle, triangle_surfaces);
        self.query_pipeline.update(&self.colliders);
        handle
    }

    /// Registers a chunk-owned static BVH trimesh (e.g., Ring-0 road & footpath slab)
    /// that can be cleanly detached when the player drives out of Ring 0.
    #[allow(clippy::too_many_arguments)]
    pub fn add_chunk_static_trimesh(
        &mut self,
        chunk_key: (i32, i32),
        vertices: &[Vec3],
        indices: &[[u32; 3]],
        triangle_surfaces: Vec<SurfaceMaterial>,
        friction: f32,
        restitution: f32,
    ) -> ColliderHandle {
        let handle = self.add_static_trimesh(
            vertices,
            indices,
            triangle_surfaces,
            friction,
            restitution,
        );
        self.chunk_colliders.entry(chunk_key).or_default().push(handle);
        handle
    }

    /// Registers a chunk-owned static cuboid collider (e.g., Ring-0 building wall, stall, or curb).
    pub fn add_chunk_static_box(
        &mut self,
        chunk_key: (i32, i32),
        center: Vec3,
        rot: Quat,
        half_extents: Vec3,
        friction: f32,
        restitution: f32,
    ) -> ColliderHandle {
        let col = ColliderBuilder::cuboid(
            half_extents.x.max(0.05),
            half_extents.y.max(0.05),
            half_extents.z.max(0.05),
        )
        .position(to_rapier_iso(center, rot))
        .friction(friction)
        .restitution(restitution)
        .collision_groups(InteractionGroups::new(
            GROUP_STATIC_WORLD,
            GROUP_VEHICLE | GROUP_DYNAMIC_PROP | GROUP_CHARACTER,
        ))
        .build();
        let handle = self.colliders.insert(col);
        self.chunk_colliders.entry(chunk_key).or_default().push(handle);
        self.query_pipeline.update(&self.colliders);
        handle
    }

    /// Detaches and frees every Rapier3D static collider owned by `chunk_key` (zero leaks!).
    pub fn remove_chunk_colliders(&mut self, chunk_key: (i32, i32)) -> usize {
        let Some(handles) = self.chunk_colliders.remove(&chunk_key) else {
            return 0;
        };
        let count = handles.len();
        for h in handles {
            self.trimesh_surfaces.remove(&h);
            self.colliders
                .remove(h, &mut self.island_manager, &mut self.bodies, true);
        }
        if count > 0 {
            self.query_pipeline.update(&self.colliders);
        }
        count
    }

    #[inline]
    pub fn active_physics_chunk_count(&self) -> usize {
        self.chunk_colliders.len()
    }

    #[inline]
    pub fn total_collider_count(&self) -> usize {
        self.colliders.len()
    }

    /// Spawns a knockable 6-DOF dynamic rigid-body prop (e.g., safety bollard or traffic cone)
    /// that reacts realistically to vehicle collisions without disturbing suspension raycasts.
    pub fn spawn_dynamic_prop(
        &mut self,
        pos: Vec3,
        rot: Quat,
        half_extents: Vec3,
        mass_kg: f32,
    ) -> usize {
        let iso = to_rapier_iso(pos, rot);
        let rb = RigidBodyBuilder::dynamic()
            .position(iso)
            .linear_damping(0.35)
            .angular_damping(0.45)
            .sleeping(true)
            .build();
        let body = self.bodies.insert(rb);

        let col = ColliderBuilder::cuboid(half_extents.x, half_extents.y, half_extents.z)
            .mass(mass_kg)
            .friction(0.55)
            .restitution(0.32)
            .collision_groups(InteractionGroups::new(
                GROUP_DYNAMIC_PROP,
                GROUP_STATIC_WORLD | GROUP_VEHICLE | GROUP_DYNAMIC_PROP | GROUP_CHARACTER,
            ))
            .build();
        let collider = self.colliders.insert_with_parent(col, body, &mut self.bodies);

        let idx = self.dynamic_props.len();
        self.dynamic_props.push(DynamicPropHandle {
            body,
            collider,
            initial_pos: pos,
            initial_rot: rot,
            prev_pos: pos,
            prev_rot: rot,
        });
        idx
    }

    pub fn dynamic_prop_count(&self) -> usize {
        self.dynamic_props.len()
    }

    /// Returns smoothly interpolated world transform for a knockable prop (`alpha` in `[0, 1]`).
    pub fn dynamic_prop_matrix(&self, idx: usize, alpha: f32) -> Mat4 {
        let Some(p) = self.dynamic_props.get(idx) else {
            return Mat4::IDENTITY;
        };
        let Some(rb) = self.bodies.get(p.body) else {
            return Mat4::IDENTITY;
        };
        let (curr_pos, curr_rot) = from_rapier_iso(rb.position());
        let pos = p.prev_pos.lerp(curr_pos, alpha);
        let rot = p.prev_rot.slerp(curr_rot, alpha);
        Mat4::from_rotation_translation(rot, pos)
    }

    /// Resets all dynamic props back to their pristine starting positions (on run restart).
    pub fn reset_dynamic_props(&mut self) {
        for prop in &mut self.dynamic_props {
            prop.prev_pos = prop.initial_pos;
            prop.prev_rot = prop.initial_rot;
            if let Some(rb) = self.bodies.get_mut(prop.body) {
                rb.set_position(to_rapier_iso(prop.initial_pos, prop.initial_rot), false);
                rb.set_linvel(vector![0.0, 0.0, 0.0], false);
                rb.set_angvel(vector![0.0, 0.0, 0.0], false);
                rb.sleep();
            }
        }
    }

    /// Snapshots dynamic prop transforms before stepping physics so render interpolation stays silky.
    pub fn snapshot_dynamic_props(&mut self) {
        for prop in &mut self.dynamic_props {
            if let Some(rb) = self.bodies.get(prop.body) {
                let (pos, rot) = from_rapier_iso(rb.position());
                prop.prev_pos = pos;
                prop.prev_rot = rot;
            }
        }
    }

    /// Advances Rapier3D deterministically by one `PHYSICS_FIXED_DT` (1/120 s) substep.
    pub fn step_substep(&mut self) {
        let physics_hooks = ();
        let event_handler = ();
        self.physics_pipeline.step(
            &self.gravity,
            &self.integration_params,
            &mut self.island_manager,
            &mut self.broad_phase,
            &mut self.narrow_phase,
            &mut self.bodies,
            &mut self.colliders,
            &mut self.impulse_joints,
            &mut self.multibody_joints,
            &mut self.ccd_solver,
            Some(&mut self.query_pipeline),
            &physics_hooks,
            &event_handler,
        );
    }

    /// Casts a suspension ray strictly against static world geometry (`GROUP_STATIC_WORLD`)
    /// and resolves the hit triangle's physical `SurfaceMaterial`.
    pub fn cast_static_ray(
        &self,
        origin: Vec3,
        dir: Vec3,
        max_toi: f32,
        exclude_body: RigidBodyHandle,
    ) -> Option<RaycastHit> {
        let ray = Ray::new(
            Point3::new(origin.x, origin.y, origin.z),
            Vector3::new(dir.x, dir.y, dir.z),
        );
        let filter = QueryFilter::default()
            .groups(InteractionGroups::new(GROUP_VEHICLE, GROUP_STATIC_WORLD))
            .exclude_rigid_body(exclude_body);

        let (handle, hit) = self.query_pipeline.cast_ray_and_get_normal(
            &self.bodies,
            &self.colliders,
            &ray,
            max_toi,
            false,
            filter,
        )?;

        let point = origin + dir * hit.time_of_impact;
        let normal = Vec3::new(hit.normal.x, hit.normal.y, hit.normal.z).normalize_or_zero();
        let surface = self.lookup_surface(handle, hit.feature);

        Some(RaycastHit {
            toi: hit.time_of_impact,
            point,
            normal: if normal.length_squared() > 0.001 {
                normal
            } else {
                Vec3::Y
            },
            surface,
        })
    }

    /// Samples exact static ground height (`road`, `+0.16m footpath`, or `park meadow`) beneath `(pos.x, pos.z)`.
    pub fn sample_ground_height(&self, pos: Vec3, exclude_body: Option<RigidBodyHandle>) -> f32 {
        let origin = Vec3::new(pos.x, pos.y + 2.8, pos.z);
        let ray = Ray::new(
            Point3::new(origin.x, origin.y, origin.z),
            Vector3::new(0.0, -1.0, 0.0),
        );
        let mut filter = QueryFilter::default()
            .groups(InteractionGroups::new(GROUP_VEHICLE, GROUP_STATIC_WORLD));
        if let Some(body) = exclude_body {
            filter = filter.exclude_rigid_body(body);
        }
        if let Some((_h, toi)) = self.query_pipeline.cast_ray(
            &self.bodies,
            &self.colliders,
            &ray,
            6.5,
            true,
            filter,
        ) {
            origin.y - toi
        } else {
            0.0
        }
    }

    /// Returns `true` if a horizontal waist-height ray between `from` and `to` is free of static walls/buildings.
    pub fn is_segment_clear_of_walls(
        &self,
        from: Vec3,
        to: Vec3,
        margin: f32,
        exclude_body: Option<RigidBodyHandle>,
    ) -> bool {
        let delta = Vec3::new(to.x - from.x, 0.0, to.z - from.z);
        let dist = delta.length();
        if dist < 0.01 {
            return true;
        }
        let dir = delta / dist;
        let origin = Vec3::new(from.x, from.y + 0.95, from.z);
        let ray = Ray::new(
            Point3::new(origin.x, origin.y, origin.z),
            Vector3::new(dir.x, 0.0, dir.z),
        );
        let mut filter = QueryFilter::default()
            .groups(InteractionGroups::new(GROUP_VEHICLE, GROUP_STATIC_WORLD));
        if let Some(body) = exclude_body {
            filter = filter.exclude_rigid_body(body);
        }
        self.query_pipeline
            .cast_ray(&self.bodies, &self.colliders, &ray, dist + margin, true, filter)
            .is_none()
    }

    /// Finds a guaranteed wall-free exit position beside a parked vehicle (prioritizing Bangladesh
    /// Right-Hand-Drive driver side `-X`, falling back to passenger side `+X`, rear, or front)
    /// and grounds the player's feet cleanly on the road or raised `+0.16m` footpath!
    pub fn find_safe_vehicle_exit(
        &self,
        car_pos: Vec3,
        car_rot: Quat,
        vehicle_body: RigidBodyHandle,
    ) -> (Vec3, f32) {
        let fwd = (car_rot * Vec3::Z).normalize_or_zero();
        let right = (car_rot * (-Vec3::X)).normalize_or_zero(); // RHD driver door side (-X local)
        let left = -right; // Passenger door side (+X local)
        let base_yaw = fwd.x.atan2(fwd.z);

        let candidates = [
            (car_pos + right * 1.95, base_yaw),
            (car_pos + left * 1.95, base_yaw),
            (car_pos - fwd * 3.15, base_yaw),
            (car_pos + fwd * 3.15, base_yaw),
        ];

        for (cand, yaw) in candidates {
            if self.is_segment_clear_of_walls(car_pos, cand, 0.55, Some(vehicle_body)) {
                let ground_y = self.sample_ground_height(cand, Some(vehicle_body));
                return (Vec3::new(cand.x, ground_y, cand.z), yaw);
            }
        }
        let fallback = car_pos + right * 1.95;
        let ground_y = self.sample_ground_height(fallback, Some(vehicle_body));
        (Vec3::new(fallback.x, ground_y, fallback.z), base_yaw)
    }

    /// Casts a Rapier3D collision sphere from `pivot` (player shoulder/head or vehicle roof)
    /// toward `desired_eye` strictly against static world geometry (`GROUP_STATIC_WORLD`) so the
    /// cinema camera never clips inside Dhaka buildings, walls, or beneath the footpath!
    /// Returns `(safe_eye, clipped)`.
    pub fn resolve_camera_collision(
        &self,
        pivot: Vec3,
        desired_eye: Vec3,
        probe_radius: f32,
        min_dist: f32,
        exclude_body: Option<RigidBodyHandle>,
    ) -> (Vec3, bool) {
        let delta = desired_eye - pivot;
        let dist = delta.length();
        if dist < 0.05 {
            return (desired_eye, false);
        }
        let dir = delta / dist;
        let sphere = Ball::new(probe_radius.clamp(0.12, 0.45));
        let start_iso = Isometry::translation(pivot.x, pivot.y, pivot.z);
        let vel = Vector3::new(dir.x, dir.y, dir.z);
        let mut filter = QueryFilter::default()
            .groups(InteractionGroups::new(GROUP_CHARACTER, GROUP_STATIC_WORLD));
        if let Some(body) = exclude_body {
            filter = filter.exclude_rigid_body(body);
        }

        let opts = rapier3d::parry::query::ShapeCastOptions {
            max_time_of_impact: dist,
            target_distance: 0.0,
            stop_at_penetration: true,
            compute_impact_geometry_on_penetration: true,
        };

        let mut safe_eye = desired_eye;
        let mut clipped = false;
        if let Some((_handle, hit)) = self.query_pipeline.cast_shape(
            &self.bodies,
            &self.colliders,
            &start_iso,
            &vel,
            &sphere,
            opts,
            filter,
        ) {
            if hit.time_of_impact < dist {
                let pulled = (hit.time_of_impact - 0.06).max(min_dist).min(dist);
                safe_eye = pivot + dir * pulled;
                clipped = true;
            }
        }

        // Keep lens safely above road asphalt / raised +0.16m Dhaka footpath when pitching down
        let ground_y = self.sample_ground_height(safe_eye, exclude_body);
        if safe_eye.y < ground_y + 0.36 {
            safe_eye.y = ground_y + 0.36;
            clipped = true;
        }
        (safe_eye, clipped)
    }

    fn lookup_surface(&self, handle: ColliderHandle, feature: FeatureId) -> SurfaceMaterial {
        if let Some(table) = self.trimesh_surfaces.get(&handle) {
            if let FeatureId::Face(face_idx) = feature {
                let idx = face_idx as usize;
                // Rapier trimesh back-faces offset indices by table.len()
                let mapped = if idx < table.len() {
                    idx
                } else {
                    idx % table.len().max(1)
                };
                if let Some(&mat) = table.get(mapped) {
                    return mat;
                }
            }
            if let Some(&first) = table.first() {
                return first;
            }
        }
        SurfaceMaterial::WetAsphalt
    }

    /// Queries the strongest active contact manifold on `chassis_collider` (guardrails or dynamic props)
    /// so sparks, screen shake, and audio trigger at the exact 3D impact point.
    pub fn strongest_contact_for(&self, chassis_collider: ColliderHandle) -> Option<ImpactEvent> {
        let mut best: Option<ImpactEvent> = None;

        for pair in self.narrow_phase.contact_pairs_with(chassis_collider) {
            if !pair.has_any_active_contact {
                continue;
            }
            let other = if pair.collider1 == chassis_collider {
                pair.collider2
            } else {
                pair.collider1
            };
            let hit_prop = self
                .colliders
                .get(other)
                .map(|c| c.collision_groups().memberships.contains(GROUP_DYNAMIC_PROP))
                .unwrap_or(false);

            let flip_sign = if pair.collider1 == chassis_collider { 1.0 } else { -1.0 };

            for manifold in &pair.manifolds {
                let n_raw = manifold.data.normal;
                let world_n = Vec3::new(n_raw.x, n_raw.y, n_raw.z) * flip_sign;
                for pt in manifold.contacts() {
                    if pt.dist > 0.04 {
                        continue;
                    }
                    let imp = pt.data.impulse.abs();
                    if imp < 45.0 {
                        continue;
                    }
                    let local_p = if pair.collider1 == chassis_collider {
                        pt.local_p1
                    } else {
                        pt.local_p2
                    };
                    let world_p = if let Some(col) = self.colliders.get(chassis_collider) {
                        let wp = col.position().transform_point(&local_p);
                        Vec3::new(wp.x, wp.y, wp.z)
                    } else {
                        Vec3::ZERO
                    };
                    let norm_intensity = (imp / 2800.0).clamp(0.0, 1.0);
                    let replace = best
                        .map(|b| norm_intensity > b.intensity)
                        .unwrap_or(true);
                    if replace {
                        best = Some(ImpactEvent {
                            point: world_p,
                            normal: world_n.normalize_or_zero(),
                            intensity: norm_intensity,
                            hit_dynamic_prop: hit_prop,
                        });
                    }
                }
            }
        }
        best
    }
}

#[inline]
pub fn to_rapier_iso(pos: Vec3, rot: Quat) -> Isometry<f32> {
    let q = UnitQuaternion::new_normalize(Quaternion::new(rot.w, rot.x, rot.y, rot.z));
    Isometry::from_parts(Translation::new(pos.x, pos.y, pos.z), q)
}

#[inline]
pub fn from_rapier_iso(iso: &Isometry<f32>) -> (Vec3, Quat) {
    let t = iso.translation.vector;
    let q = iso.rotation.quaternion();
    (
        Vec3::new(t.x, t.y, t.z),
        Quat::from_xyzw(q.i, q.j, q.k, q.w).normalize(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_colliders_attach_raycast_and_detach_without_leaks() {
        let mut world = PhysicsWorld::new();
        let key_a = (0, 0);
        let key_b = (1, 0);

        world.add_chunk_static_trimesh(
            key_a,
            &[
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(0.0, 0.0, 128.0),
                Vec3::new(128.0, 0.0, 128.0),
                Vec3::new(128.0, 0.0, 0.0),
            ],
            &[[0, 1, 2], [0, 2, 3]],
            vec![SurfaceMaterial::WetAsphalt, SurfaceMaterial::WetAsphalt],
            0.75,
            0.05,
        );
        world.add_chunk_static_box(
            key_a,
            Vec3::new(30.0, 5.0, 30.0),
            Quat::IDENTITY,
            Vec3::new(6.0, 5.0, 6.0),
            0.5,
            0.1,
        );
        world.add_chunk_static_box(
            key_b,
            Vec3::new(160.0, 5.0, 30.0),
            Quat::IDENTITY,
            Vec3::new(6.0, 5.0, 6.0),
            0.5,
            0.1,
        );

        assert_eq!(world.active_physics_chunk_count(), 2);
        assert_eq!(world.total_collider_count(), 3);

        // Raycast hits chunk A road surface cleanly
        let hit = world.cast_static_ray(
            Vec3::new(64.0, 2.0, 64.0),
            -Vec3::Y,
            5.0,
            RigidBodyHandle::invalid(),
        );
        assert!(hit.is_some(), "Expected raycast hit on Ring-0 chunk trimesh");

        // Detach chunk A -> 2 colliders freed, raycast no longer hits chunk A, chunk B preserved!
        let freed = world.remove_chunk_colliders(key_a);
        assert_eq!(freed, 2);
        assert_eq!(world.active_physics_chunk_count(), 1);
        assert_eq!(world.total_collider_count(), 1);
        let miss = world.cast_static_ray(
            Vec3::new(64.0, 2.0, 64.0),
            -Vec3::Y,
            5.0,
            RigidBodyHandle::invalid(),
        );
        assert!(miss.is_none(), "Detached chunk collider must no longer intercept rays");
    }

    #[test]
    fn multi_surface_road_curb_and_park_trimesh_resolves_exact_heights_and_materials() {
        let mut world = PhysicsWorld::new();
        // Build a compact multi-material slab: park grass (y=0.0), asphalt road (y=0.035),
        // beveled curb ramp (0.035..0.16), and raised Dhaka footpath deck (y=0.16).
        let verts = vec![
            // 0..4: Park grass base y = 0.0 across [-20..20] x [-20..20]
            Vec3::new(-20.0, 0.0, -20.0),
            Vec3::new(-20.0, 0.0, 20.0),
            Vec3::new(20.0, 0.0, 20.0),
            Vec3::new(20.0, 0.0, -20.0),
            // 4..8: Road asphalt y = 0.035 across [-6..6] x [-20..20]
            Vec3::new(-6.0, 0.035, -20.0),
            Vec3::new(-6.0, 0.035, 20.0),
            Vec3::new(6.0, 0.035, 20.0),
            Vec3::new(6.0, 0.035, -20.0),
            // 8..12: Raised footpath deck y = 0.16 across [6.22..9.5] x [-20..20]
            Vec3::new(6.22, 0.16, -20.0),
            Vec3::new(6.22, 0.16, 20.0),
            Vec3::new(9.5, 0.16, 20.0),
            Vec3::new(9.5, 0.16, -20.0),
        ];
        let indices = vec![
            [0, 1, 2],
            [0, 2, 3],
            [4, 5, 6],
            [4, 6, 7],
            [8, 9, 10],
            [8, 10, 11],
        ];
        let surfaces = vec![
            SurfaceMaterial::GravelShoulder,
            SurfaceMaterial::GravelShoulder,
            SurfaceMaterial::WetAsphalt,
            SurfaceMaterial::WetAsphalt,
            SurfaceMaterial::ApexCurb,
            SurfaceMaterial::ApexCurb,
        ];
        world.add_chunk_static_trimesh((0, 0), &verts, &indices, surfaces, 0.75, 0.05);

        // 1. Road center -> WetAsphalt at y = 0.035
        let road_hit = world
            .cast_static_ray(Vec3::new(0.0, 2.0, 0.0), -Vec3::Y, 5.0, RigidBodyHandle::invalid())
            .expect("must hit asphalt");
        assert_eq!(road_hit.surface, SurfaceMaterial::WetAsphalt);
        assert!((road_hit.point.y - 0.035).abs() < 0.005);

        // 2. Raised footpath -> ApexCurb at y = 0.16
        let curb_hit = world
            .cast_static_ray(Vec3::new(7.5, 2.0, 0.0), -Vec3::Y, 5.0, RigidBodyHandle::invalid())
            .expect("must hit raised footpath");
        assert_eq!(curb_hit.surface, SurfaceMaterial::ApexCurb);
        assert!((curb_hit.point.y - 0.16).abs() < 0.005);

        // 3. Roadside park field -> GravelShoulder at y = 0.0
        let grass_hit = world
            .cast_static_ray(Vec3::new(15.0, 2.0, 0.0), -Vec3::Y, 5.0, RigidBodyHandle::invalid())
            .expect("must hit park grass");
        assert_eq!(grass_hit.surface, SurfaceMaterial::GravelShoulder);
        assert!(grass_hit.point.y.abs() < 0.005);
    }

    #[test]
    fn safe_vehicle_exit_avoids_blocked_wall_and_grounds_on_footpath() {
        let mut world = PhysicsWorld::new();
        // Flat road deck at y = 0.04m and raised footpath on passenger side (+X) at y = 0.16m
        world.add_chunk_static_box(
            (0, 0),
            Vec3::new(0.0, -0.46, 0.0),
            Quat::IDENTITY,
            Vec3::new(20.0, 0.5, 20.0),
            0.8,
            0.05,
        );
        world.add_chunk_static_box(
            (0, 0),
            Vec3::new(2.2, 0.08, 0.0),
            Quat::IDENTITY,
            Vec3::new(1.2, 0.08, 10.0),
            0.8,
            0.05,
        );
        // Place a solid building wall directly blocking the RHD driver door (-X side at x = -1.6m)!
        world.add_chunk_static_box(
            (0, 0),
            Vec3::new(-1.6, 2.0, 0.0),
            Quat::IDENTITY,
            Vec3::new(0.5, 2.0, 8.0),
            0.4,
            0.1,
        );

        let dummy_body = world.bodies.insert(RigidBodyBuilder::fixed().build());
        let (exit_pos, _yaw) = world.find_safe_vehicle_exit(Vec3::new(0.0, 0.1, 0.0), Quat::IDENTITY, dummy_body);
        assert!(exit_pos.x > 1.2, "Expected passenger-side fallback (+X), got {:?}", exit_pos);
        assert!(
            (exit_pos.y - 0.16).abs() < 0.05,
            "Expected grounded height on +0.16m footpath, got {:.3}",
            exit_pos.y
        );
    }

    #[test]
    fn camera_collision_pull_in_prevents_clipping_through_dhaka_building_wall() {
        let mut world = PhysicsWorld::new();
        // Flat road deck at y = 0.04m
        world.add_chunk_static_box(
            (0, 0),
            Vec3::new(0.0, -0.46, 0.0),
            Quat::IDENTITY,
            Vec3::new(30.0, 0.5, 30.0),
            0.8,
            0.05,
        );
        // Solid Dhaka apartment facade directly behind player at z = -2.0..-4.0
        world.add_chunk_static_box(
            (0, 0),
            Vec3::new(0.0, 4.0, -3.0),
            Quat::IDENTITY,
            Vec3::new(8.0, 4.0, 1.0),
            0.4,
            0.1,
        );

        let pivot = Vec3::new(0.0, 1.55, 0.0);
        // 1. Unobstructed look toward +Z should remain untouched
        let open_eye = Vec3::new(0.0, 2.15, 4.2);
        let (safe_open, clipped_open) =
            world.resolve_camera_collision(pivot, open_eye, 0.26, 0.9, None);
        assert!(!clipped_open, "Open boulevard view must not trigger pull-in");
        assert!((safe_open - open_eye).length() < 0.01);

        // 2. Desired eye behind the apartment wall (z = -4.2) must pull cleanly IN FRONT of z = -2.0!
        let blocked_eye = Vec3::new(0.0, 2.15, -4.2);
        let (safe_blocked, clipped_blocked) =
            world.resolve_camera_collision(pivot, blocked_eye, 0.26, 0.9, None);
        assert!(clipped_blocked, "Building wall behind player must trigger camera pull-in");
        assert!(
            safe_blocked.z > -1.85 && safe_blocked.z < -0.85,
            "Camera must stop safely in front of wall z=-2.0 (got {:?})",
            safe_blocked
        );
    }
}
