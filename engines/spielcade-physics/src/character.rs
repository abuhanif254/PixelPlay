//! Spielcade Engine v3.0 — Phase 2, Day 13: Rapier3D KinematicCharacterController Rig
//!
//! Provides deterministic GTA-style on-foot capsule locomotion against Ring-0 Dhaka road,
//! raised `+0.16m` footpath curbs, building walls, and parked vehicles:
//! - Smooth diagonal obstacle wall-sliding (zero dead stops or clipping)
//! - Automatic curb & stair step-climbing (`CharacterAutostep`, up to `0.34m`)
//! - Smooth curb step-down snap-to-ground (`0.32m`)
//! - Grounded jump (`Space`) & gravity with responsive air control

use glam::Vec3;
use rapier3d::control::{CharacterAutostep, CharacterLength, KinematicCharacterController};
use rapier3d::na::{Isometry3, Translation3, Unit, Vector3};
use rapier3d::prelude::*;

use crate::world::{
    PhysicsWorld, GROUP_CHARACTER, GROUP_DYNAMIC_PROP, GROUP_STATIC_WORLD, GROUP_VEHICLE,
};

#[derive(Clone, Copy, Debug)]
pub struct CharacterConfig {
    /// Half-height of the inner cylinder segment (`total height = 2 * (half_height + radius) = 1.76m`).
    pub capsule_half_height: f32,
    /// Capsule collision radius (`0.33m` -> `0.66m` shoulder width).
    pub capsule_radius: f32,
    pub walk_speed_ms: f32,
    pub sprint_speed_ms: f32,
    pub jump_speed_ms: f32,
    pub gravity_ms2: f32,
    pub autostep_max_height: f32,
    pub autostep_min_width: f32,
    pub snap_to_ground_dist: f32,
    pub max_slope_climb_rad: f32,
    pub min_slope_slide_rad: f32,
}

impl Default for CharacterConfig {
    fn default() -> Self {
        Self {
            capsule_half_height: 0.55,
            capsule_radius: 0.33,
            walk_speed_ms: 3.35,
            sprint_speed_ms: 6.75,
            jump_speed_ms: 5.15,
            gravity_ms2: 16.5,
            autostep_max_height: 0.34,
            autostep_min_width: 0.20,
            snap_to_ground_dist: 0.32,
            max_slope_climb_rad: 48.0_f32.to_radians(),
            min_slope_slide_rad: 54.0_f32.to_radians(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CharacterStepResult {
    pub feet_pos: Vec3,
    pub horizontal_speed_ms: f32,
    pub vertical_speed_ms: f32,
    pub grounded: bool,
    pub is_sliding_down_slope: bool,
    pub collided_wall: bool,
    pub stepped_up: bool,
}

pub struct CharacterControllerRig {
    pub config: CharacterConfig,
    pub feet_pos: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    pub grounded: bool,
    pub is_sprinting: bool,
    controller: KinematicCharacterController,
}

impl CharacterControllerRig {
    pub fn new(feet_pos: Vec3, yaw: f32, config: CharacterConfig) -> Self {
        let controller = KinematicCharacterController {
            up: Unit::new_normalize(Vector3::new(0.0, 1.0, 0.0)),
            offset: CharacterLength::Absolute(0.025),
            slide: true,
            autostep: Some(CharacterAutostep {
                max_height: CharacterLength::Absolute(config.autostep_max_height),
                min_width: CharacterLength::Absolute(config.autostep_min_width),
                include_dynamic_bodies: false,
            }),
            max_slope_climb_angle: config.max_slope_climb_rad,
            min_slope_slide_angle: config.min_slope_slide_rad,
            snap_to_ground: Some(CharacterLength::Absolute(config.snap_to_ground_dist)),
            normal_nudge_factor: 1.0e-4,
        };
        Self {
            config,
            feet_pos,
            velocity: Vec3::ZERO,
            yaw,
            grounded: true,
            is_sprinting: false,
            controller,
        }
    }

    #[inline]
    pub fn capsule_center_offset_y(&self) -> f32 {
        self.config.capsule_half_height + self.config.capsule_radius
    }

    pub fn teleport(&mut self, feet_pos: Vec3, yaw: f32) {
        self.feet_pos = feet_pos;
        self.velocity = Vec3::ZERO;
        self.yaw = yaw;
        self.grounded = true;
        self.is_sprinting = false;
    }

    /// Steps the Rapier3D `KinematicCharacterController` by `dt` seconds against Ring-0 static roads,
    /// raised `+0.16m` footpath curbs, buildings, and parked vehicles.
    pub fn step(
        &mut self,
        world: &PhysicsWorld,
        wish_dir_xz: Vec3,
        sprinting: bool,
        jump_pressed: bool,
        dt: f32,
    ) -> CharacterStepResult {
        let dt = dt.clamp(1.0 / 240.0, 0.05);
        let flat_wish = Vec3::new(wish_dir_xz.x, 0.0, wish_dir_xz.z);
        let has_input = flat_wish.length_squared() > 1e-4;
        let move_dir = if has_input {
            flat_wish.normalize()
        } else {
            Vec3::ZERO
        };

        self.is_sprinting = has_input && sprinting;
        let max_speed = if self.is_sprinting {
            self.config.sprint_speed_ms
        } else {
            self.config.walk_speed_ms
        };
        let target_vx = move_dir.x * max_speed;
        let target_vz = move_dir.z * max_speed;
        let accel = if self.grounded {
            if has_input { 18.0 } else { 22.0 }
        } else {
            6.5
        };
        let blend = (dt * accel).min(1.0);
        self.velocity.x += (target_vx - self.velocity.x) * blend;
        self.velocity.z += (target_vz - self.velocity.z) * blend;
        if !has_input && (self.velocity.x * self.velocity.x + self.velocity.z * self.velocity.z) < 0.002 {
            self.velocity.x = 0.0;
            self.velocity.z = 0.0;
        }

        let jumped_this_step = self.grounded && jump_pressed;
        if jumped_this_step {
            self.velocity.y = self.config.jump_speed_ms;
            self.grounded = false;
            // Temporarily disable snap_to_ground on takeoff so the character leaves the ground cleanly!
            self.controller.snap_to_ground = None;
        } else {
            if self.grounded {
                // Keep a gentle downward bias when grounded so snap_to_ground adheres smoothly off curbs.
                self.velocity.y = -0.45;
                self.controller.snap_to_ground =
                    Some(CharacterLength::Absolute(self.config.snap_to_ground_dist));
            } else {
                self.velocity.y = (self.velocity.y - self.config.gravity_ms2 * dt).max(-24.0);
                // Re-enable snap_to_ground only once descending so upward jumps aren't pulled back down!
                self.controller.snap_to_ground = if self.velocity.y <= 0.0 {
                    Some(CharacterLength::Absolute(self.config.snap_to_ground_dist))
                } else {
                    None
                };
            }
        }

        let capsule = Capsule::new_y(self.config.capsule_half_height, self.config.capsule_radius);
        let center_y = self.feet_pos.y + self.capsule_center_offset_y();
        let iso = Isometry3::from_parts(
            Translation3::new(self.feet_pos.x, center_y, self.feet_pos.z),
            rapier3d::na::UnitQuaternion::identity(),
        );
        let desired = Vector3::new(
            self.velocity.x * dt,
            self.velocity.y * dt,
            self.velocity.z * dt,
        );

        let filter = QueryFilter::default().groups(InteractionGroups::new(
            GROUP_CHARACTER,
            GROUP_STATIC_WORLD | GROUP_VEHICLE | GROUP_DYNAMIC_PROP,
        ));

        let mut collided_wall = false;
        let mut hit_ceiling = false;
        let effective = self.controller.move_shape(
            dt,
            &world.bodies,
            &world.colliders,
            &world.query_pipeline,
            &capsule,
            &iso,
            desired,
            filter,
            |col| {
                let ny = col.hit.normal1.y;
                if ny.abs() < 0.48 {
                    collided_wall = true;
                } else if ny < -0.55 {
                    hit_ceiling = true;
                }
            },
        );

        let dx = effective.translation.x;
        let dy = effective.translation.y;
        let dz = effective.translation.z;
        self.feet_pos.x += dx;
        self.feet_pos.y += dy;
        self.feet_pos.z += dz;

        // Guard against stepping outside unloaded Ring-0 bounds
        if self.feet_pos.y < -1.5 {
            self.feet_pos.y = world.sample_ground_height(self.feet_pos, None);
            self.velocity.y = 0.0;
            self.grounded = true;
        } else {
            self.grounded = effective.grounded && !jumped_this_step;
            if self.grounded && self.velocity.y < 0.0 {
                self.velocity.y = 0.0;
            }
            if hit_ceiling && self.velocity.y > 0.0 {
                self.velocity.y = 0.0;
            }
        }

        let actual_horiz_speed = (dx * dx + dz * dz).sqrt() / dt;
        let stepped_up = dy > 0.025 && self.grounded && !jumped_this_step;

        if has_input && actual_horiz_speed > 0.08 {
            let target_yaw = move_dir.x.atan2(move_dir.z);
            let diff = (target_yaw - self.yaw + std::f32::consts::PI)
                .rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            self.yaw += diff * (dt * 12.0).min(1.0);
        }

        CharacterStepResult {
            feet_pos: self.feet_pos,
            horizontal_speed_ms: actual_horiz_speed,
            vertical_speed_ms: self.velocity.y,
            grounded: self.grounded,
            is_sliding_down_slope: effective.is_sliding_down_slope,
            collided_wall,
            stepped_up,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::SurfaceMaterial;
    use glam::Quat;

    fn build_flat_road_world() -> PhysicsWorld {
        let mut w = PhysicsWorld::new();
        let verts = vec![
            Vec3::new(-40.0, 0.035, -40.0),
            Vec3::new(40.0, 0.035, -40.0),
            Vec3::new(40.0, 0.035, 40.0),
            Vec3::new(-40.0, 0.035, 40.0),
        ];
        let idx = vec![[0, 3, 1], [1, 3, 2]];
        w.add_chunk_static_trimesh(
            (0, 0),
            &verts,
            &idx,
            vec![SurfaceMaterial::WetAsphalt; 2],
            0.8,
            0.05,
        );
        w
    }

    #[test]
    fn character_controller_autosteps_dhaka_footpath_curb_and_snaps_down() {
        let mut world = build_flat_road_world();
        // Add a sharp +0.16m Dhaka raised footpath slab spanning z in [1.5, 4.5] (top y = 0.195m, 16cm step!)
        world.add_chunk_static_box(
            (0, 0),
            Vec3::new(0.0, 0.035 + 0.08, 3.0),
            Quat::IDENTITY,
            Vec3::new(12.0, 0.08, 1.5),
            0.8,
            0.02,
        );

        let mut rig = CharacterControllerRig::new(
            Vec3::new(0.0, 0.035, 0.0),
            0.0,
            CharacterConfig::default(),
        );

        let mut max_y = 0.0_f32;
        let mut saw_step_up = false;
        // Walk onto the raised footpath (z = 0 -> ~3.0)
        for _ in 0..75 {
            let res = rig.step(&world, Vec3::Z, false, false, 1.0 / 60.0);
            max_y = max_y.max(res.feet_pos.y);
            if res.stepped_up {
                saw_step_up = true;
            }
        }
        assert!(
            rig.feet_pos.z > 2.2 && max_y >= 0.16 && rig.grounded,
            "Character must automatically climb +0.16m Dhaka footpath curb (z={}, max_y={}, grounded={})",
            rig.feet_pos.z,
            max_y,
            rig.grounded
        );
        assert!(saw_step_up, "Expected Rapier3D autostep climb to trigger when stepping onto footpath");

        // Continue walking off the far side of the footpath (z > 5.0) and verify smooth snap-to-ground!
        for _ in 0..75 {
            rig.step(&world, Vec3::Z, false, false, 1.0 / 60.0);
        }
        assert!(
            rig.feet_pos.z > 5.2 && rig.grounded && (rig.feet_pos.y - 0.035).abs() < 0.05,
            "Character must snap smoothly back onto road asphalt after stepping off footpath (pos={:?}, grounded={})",
            rig.feet_pos,
            rig.grounded
        );
    }

    #[test]
    fn character_controller_slides_smoothly_along_diagonal_building_wall() {
        let mut world = build_flat_road_world();
        // Place solid Dhaka apartment facade at x = 1.0..3.0, z = -10..10
        world.add_chunk_static_box(
            (0, 0),
            Vec3::new(2.0, 4.0, 0.0),
            Quat::IDENTITY,
            Vec3::new(1.0, 4.0, 10.0),
            0.4,
            0.05,
        );

        let mut rig = CharacterControllerRig::new(
            Vec3::new(0.0, 0.035, 0.0),
            0.0,
            CharacterConfig::default(),
        );
        let mut hit_wall = false;
        // Sprint diagonally (+X, +Z) into the wall for 1 second
        for _ in 0..60 {
            let res = rig.step(&world, Vec3::new(1.0, 0.0, 1.0), true, false, 1.0 / 60.0);
            if res.collided_wall {
                hit_wall = true;
            }
        }
        assert!(hit_wall, "Expected wall contact along solid Dhaka facade");
        assert!(
            rig.feet_pos.x < 0.72,
            "Character capsule (r=0.33m) must never penetrate building wall at x=1.0 (got x={})",
            rig.feet_pos.x
        );
        assert!(
            rig.feet_pos.z > 2.2,
            "Character must slide smoothly forward along the facade instead of stopping dead (got z={})",
            rig.feet_pos.z
        );
    }

    #[test]
    fn character_controller_jump_leaves_ground_and_lands_cleanly() {
        let world = build_flat_road_world();
        let mut rig = CharacterControllerRig::new(
            Vec3::new(0.0, 0.035, 0.0),
            0.0,
            CharacterConfig::default(),
        );

        let mut max_air_y = 0.0_f32;
        let mut saw_airborne = false;
        for step in 0..90 {
            let res = rig.step(&world, Vec3::Z, false, step == 2, 1.0 / 60.0);
            if !res.grounded {
                saw_airborne = true;
            }
            max_air_y = max_air_y.max(res.feet_pos.y);
        }
        assert!(saw_airborne && max_air_y > 0.45, "Jump must lift character cleanly off the road (max_y={max_air_y})");
        assert!(
            rig.grounded && (rig.feet_pos.y - 0.035).abs() < 0.05,
            "Character must land cleanly back onto asphalt after jump (pos={:?}, grounded={})",
            rig.feet_pos,
            rig.grounded
        );
    }
}
