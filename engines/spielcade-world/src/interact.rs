//! Spielcade Engine v3.0 — Phase 2, Day 15: Roadside Street-Life Proximity Interaction System
//!
//! Powers authentic Dhaka footpath interactions when exploring on foot:
//! - Pan & Tong Tea Stalls (`Press E — Order Cha & Pan ৳20`)
//! - Street Food Fuchka / Chotpoti Carts (`Press E — Order Fuchka & Chotpoti ৳30`)
//! - Roadside & Park Benches (`Press E — Rest on Bench` ↔ `Press E or Move — Stand Up`)
//! - Roadside Playground Overlooks (`Press E — Watch Dhaka Maidan Field`)
//! - Seamless fallback to parked vehicle re-entry (`Press F — Enter VX-09 Supercar`)

use glam::{Quat, Vec3};
use hecs::Entity;

use crate::components::{InteractableComp, InteractableKind, Transform};
use crate::world::OpenWorldEcs;

/// Closest in-range street-level interactable discovered around the on-foot player.
#[derive(Copy, Clone, Debug)]
pub struct NearbyInteractable {
    pub entity: Entity,
    pub kind: InteractableKind,
    pub pos: Vec3,
    pub rot: Quat,
    pub cost_bdt: u32,
    pub distance_m: f32,
}

impl NearbyInteractable {
    /// Returns the crisp GTA-style action prompt pill text shown above the bottom HUD bar.
    pub fn prompt_text(&self) -> &'static str {
        match self.kind {
            InteractableKind::PanTeaStall => "Press E — Order Cha & Pan ৳20",
            InteractableKind::StreetFoodCart => "Press E — Order Fuchka & Chotpoti ৳30",
            InteractableKind::ParkBench => "Press E — Rest on Bench",
            InteractableKind::PlaygroundViewpoint => "Press E — Watch Dhaka Maidan Field",
            InteractableKind::ShoppingMall => "Press E — Browse Gulshan Arcade",
            InteractableKind::PoliceStation => "Press E — Dhaka Metro Thana",
            InteractableKind::ParkedVehicle => "Press F — Enter VX-09 Supercar",
        }
    }
}

/// Structured result emitted when the player executes a roadside street-life interaction (`Press E`).
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct InteractionOutcome {
    pub succeeded: bool,
    pub message: &'static str,
    pub spent_bdt: u32,
    pub score_bonus: f32,
    pub nitro_bonus: f32,
    pub sat_on_bench: Option<(Vec3, f32)>,
    pub look_toward_yaw: Option<f32>,
}

/// Scans all `InteractableComp` entities in loaded Ring-0 chunks and returns the nearest one
/// within its trigger `radius_m` (ignoring vertical height jitter so road vs `+0.16m` footpath works smoothly).
pub fn find_nearest_interactable(world: &OpenWorldEcs, player_pos: Vec3) -> Option<NearbyInteractable> {
    let mut best: Option<NearbyInteractable> = None;

    for (entity, (xf, inter)) in world.ecs.query::<(&Transform, &InteractableComp)>().iter() {
        let dx = xf.pos.x - player_pos.x;
        let dz = xf.pos.z - player_pos.z;
        let dist_xz = (dx * dx + dz * dz).sqrt();
        if dist_xz <= inter.radius_m {
            let replace = match best {
                None => true,
                Some(prev) => dist_xz < prev.distance_m,
            };
            if replace {
                best = Some(NearbyInteractable {
                    entity,
                    kind: inter.kind,
                    pos: xf.pos,
                    rot: xf.rot,
                    cost_bdt: inter.cost_bdt,
                    distance_m: dist_xz,
                });
            }
        }
    }
    best
}

/// Executes the street-life interaction on `target`, updating `world.player.wallet_bdt`, `stamina`,
/// and `mode` (e.g., transitioning to `PlayerMode::Sitting` on a roadside bench).
pub fn execute_interaction(
    world: &mut OpenWorldEcs,
    target: &NearbyInteractable,
) -> InteractionOutcome {
    match target.kind {
        InteractableKind::PanTeaStall => {
            if world.player.spend_bdt(target.cost_bdt) {
                world.player.stamina = 100.0;
                InteractionOutcome {
                    succeeded: true,
                    message: "ORDERED HOT TONG CHA & MISTI PAN (-৳20) • ENERGY 100%",
                    spent_bdt: target.cost_bdt,
                    score_bonus: 120.0,
                    nitro_bonus: 25.0,
                    sat_on_bench: None,
                    look_toward_yaw: None,
                }
            } else {
                InteractionOutcome {
                    succeeded: false,
                    message: "NOT ENOUGH TAKA FOR CHA & PAN (৳20 NEEDED)",
                    spent_bdt: 0,
                    score_bonus: 0.0,
                    nitro_bonus: 0.0,
                    sat_on_bench: None,
                    look_toward_yaw: None,
                }
            }
        }
        InteractableKind::StreetFoodCart => {
            if world.player.spend_bdt(target.cost_bdt) {
                world.player.stamina = 100.0;
                InteractionOutcome {
                    succeeded: true,
                    message: "ORDERED SPICY DHAKA FUCHKA (-৳30) • ENERGY 100%",
                    spent_bdt: target.cost_bdt,
                    score_bonus: 150.0,
                    nitro_bonus: 35.0,
                    sat_on_bench: None,
                    look_toward_yaw: None,
                }
            } else {
                InteractionOutcome {
                    succeeded: false,
                    message: "NOT ENOUGH TAKA FOR FUCHKA CART (৳30 NEEDED)",
                    spent_bdt: 0,
                    score_bonus: 0.0,
                    nitro_bonus: 0.0,
                    sat_on_bench: None,
                    look_toward_yaw: None,
                }
            }
        }
        InteractableKind::ParkBench => {
            let bench_fwd = (target.rot * Vec3::Z).normalize_or_zero();
            let seat_yaw = bench_fwd.x.atan2(bench_fwd.z);
            let seat_pos = target.pos + bench_fwd * 0.08;
            if world.player.begin_sitting(seat_pos, seat_yaw) {
                InteractionOutcome {
                    succeeded: true,
                    message: "RESTING ON DHAKA BENCH • PRESS E OR MOVE TO STAND UP",
                    spent_bdt: 0,
                    score_bonus: 40.0,
                    nitro_bonus: 0.0,
                    sat_on_bench: Some((seat_pos, seat_yaw)),
                    look_toward_yaw: Some(seat_yaw),
                }
            } else {
                InteractionOutcome {
                    succeeded: false,
                    message: "CANNOT SIT RIGHT NOW",
                    spent_bdt: 0,
                    score_bonus: 0.0,
                    nitro_bonus: 0.0,
                    sat_on_bench: None,
                    look_toward_yaw: None,
                }
            }
        }
        InteractableKind::PlaygroundViewpoint => {
            let view_fwd = (target.rot * Vec3::Z).normalize_or_zero();
            let look_yaw = view_fwd.x.atan2(view_fwd.z);
            world.player.stamina = (world.player.stamina + 35.0).min(100.0);
            InteractionOutcome {
                succeeded: true,
                message: "DHAKA MAIDAN OVERLOOK — FOOTBALL & CRICKET FIELD (+100)",
                spent_bdt: 0,
                score_bonus: 100.0,
                nitro_bonus: 15.0,
                sat_on_bench: None,
                look_toward_yaw: Some(look_yaw),
            }
        }
        _ => InteractionOutcome {
            succeeded: true,
            message: "DHAKA STREET LANDMARK DISCOVERED",
            spent_bdt: 0,
            score_bonus: 50.0,
            nitro_bonus: 0.0,
            sat_on_bench: None,
            look_toward_yaw: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::ChunkCoord;
    use crate::player::PlayerMode;

    #[test]
    fn day15_pan_stall_and_food_cart_deduct_taka_restore_stamina_and_guard_empty_wallet() {
        let mut world = OpenWorldEcs::new(2026);
        world.player.mode = PlayerMode::OnFoot;
        world.player.wallet_bdt = 45;
        world.player.stamina = 32.0;

        let c0 = ChunkCoord::new(0, 0);
        world.spawn_in_chunk(
            c0,
            0,
            (
                Transform::from_pos(Vec3::new(10.0, 0.16, 10.0)),
                InteractableComp {
                    kind: InteractableKind::PanTeaStall,
                    cost_bdt: 20,
                    radius_m: 4.2,
                },
            ),
        );
        world.spawn_in_chunk(
            c0,
            0,
            (
                Transform::from_pos(Vec3::new(22.0, 0.16, 10.0)),
                InteractableComp {
                    kind: InteractableKind::StreetFoodCart,
                    cost_bdt: 30,
                    radius_m: 4.2,
                },
            ),
        );

        // 1. Out of range -> None
        assert!(find_nearest_interactable(&world, Vec3::new(0.0, 0.0, 0.0)).is_none());

        // 2. Walk up to Pan/Tea stall -> order Cha & Pan ৳20!
        let near_stall = find_nearest_interactable(&world, Vec3::new(12.2, 0.16, 10.0))
            .expect("must detect Pan/Tea stall within 4.2m");
        assert_eq!(near_stall.prompt_text(), "Press E — Order Cha & Pan ৳20");
        let res1 = execute_interaction(&mut world, &near_stall);
        assert!(res1.succeeded);
        assert_eq!(res1.spent_bdt, 20);
        assert_eq!(world.player.wallet_bdt, 25);
        assert!((world.player.stamina - 100.0).abs() < 0.01);

        // 3. Walk up to Street Food Cart (৳30) with only ৳25 left -> politely rejected!
        let near_cart = find_nearest_interactable(&world, Vec3::new(20.5, 0.16, 10.0))
            .expect("must detect Street Food Cart within 4.2m");
        assert_eq!(near_cart.prompt_text(), "Press E — Order Fuchka & Chotpoti ৳30");
        let res2 = execute_interaction(&mut world, &near_cart);
        assert!(!res2.succeeded);
        assert_eq!(world.player.wallet_bdt, 25);
    }

    #[test]
    fn day15_park_bench_sit_restores_stamina_and_stands_up_cleanly() {
        let mut world = OpenWorldEcs::new(2026);
        world.player.mode = PlayerMode::OnFoot;
        world.player.stamina = 40.0;

        let c0 = ChunkCoord::new(1, 0);
        world.spawn_in_chunk(
            c0,
            0,
            (
                Transform::from_pos_yaw(Vec3::new(18.0, 0.16, 18.0), std::f32::consts::FRAC_PI_2),
                InteractableComp {
                    kind: InteractableKind::ParkBench,
                    cost_bdt: 0,
                    radius_m: 3.2,
                },
            ),
        );

        let bench = find_nearest_interactable(&world, Vec3::new(16.5, 0.16, 18.2))
            .expect("must detect roadside park bench within 3.2m");
        assert_eq!(bench.prompt_text(), "Press E — Rest on Bench");

        let out = execute_interaction(&mut world, &bench);
        assert!(out.succeeded);
        assert!(out.sat_on_bench.is_some());
        assert!(world.player.mode.is_sitting());
        assert_eq!(world.player.mode.label(), "RESTING");

        // Resting for 2.5 seconds must rapidly restore stamina back to 100%!
        world.player.tick_stamina(false, 2.5);
        assert!((world.player.stamina - 100.0).abs() < 0.01);

        // Standing up returns cleanly to PlayerMode::OnFoot!
        assert!(world.player.stand_up().is_some());
        assert_eq!(world.player.mode, PlayerMode::OnFoot);
    }

    #[test]
    fn day15_playground_overlook_triggers_vista_and_restores_energy() {
        let mut world = OpenWorldEcs::new(2026);
        world.player.mode = PlayerMode::OnFoot;
        world.player.stamina = 50.0;

        world.spawn_in_chunk(
            ChunkCoord::new(1, 0),
            0,
            (
                Transform::from_pos_yaw(Vec3::new(144.0, 0.16, 88.0), std::f32::consts::FRAC_PI_2),
                InteractableComp {
                    kind: InteractableKind::PlaygroundViewpoint,
                    cost_bdt: 0,
                    radius_m: 5.0,
                },
            ),
        );

        let vista = find_nearest_interactable(&world, Vec3::new(142.0, 0.16, 88.0))
            .expect("must detect playground viewpoint along park footpath");
        assert_eq!(vista.prompt_text(), "Press E — Watch Dhaka Maidan Field");
        let res = execute_interaction(&mut world, &vista);
        assert!(res.succeeded);
        assert!(res.look_toward_yaw.is_some());
        assert!((world.player.stamina - 85.0).abs() < 0.01);
    }
}
