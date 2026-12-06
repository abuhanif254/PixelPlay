//! Third-Person Player Mode State Machine, Police Wanted Heat & In-Car Radio Controller.

use glam::Vec3;
use hecs::Entity;

/// Seamless Driving <-> On-Foot <-> Sitting <-> Arrested state machine for the player character.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum PlayerMode {
    Driving {
        vehicle: Entity,
        engine_running: bool,
    },
    ExitingVehicle {
        vehicle: Entity,
        progress: f32,
    },
    OnFoot,
    Sitting {
        seat_pos: Vec3,
        seat_yaw: f32,
        rest_sec: f32,
    },
    EnteringVehicle {
        vehicle: Entity,
        progress: f32,
    },
    Arrested {
        fine_bdt: u32,
        timer_sec: f32,
    },
}

impl PlayerMode {
    #[inline]
    pub fn label(&self) -> &'static str {
        match self {
            Self::Driving { engine_running: true, .. } => "DRIVING",
            Self::Driving { engine_running: false, .. } => "PARKED",
            Self::ExitingVehicle { .. } => "EXITING",
            Self::OnFoot => "ON FOOT",
            Self::Sitting { .. } => "RESTING",
            Self::EnteringVehicle { .. } => "ENTERING",
            Self::Arrested { .. } => "BUSTED",
        }
    }

    #[inline]
    pub fn is_in_vehicle(&self) -> bool {
        matches!(self, Self::Driving { .. })
    }

    #[inline]
    pub fn is_sitting(&self) -> bool {
        matches!(self, Self::Sitting { .. })
    }

    #[inline]
    pub fn active_vehicle(&self) -> Option<Entity> {
        match *self {
            Self::Driving { vehicle, .. }
            | Self::ExitingVehicle { vehicle, .. }
            | Self::EnteringVehicle { vehicle, .. } => Some(vehicle),
            _ => None,
        }
    }
}

/// 5-Star Dhaka Metropolitan Police Wanted Heat & Fine Tracker.
#[derive(Copy, Clone, Debug, Default)]
pub struct WantedState {
    /// Heat points (`0.0..=500.0`, every 100 pts = +1 Wanted Star up to 5).
    pub heat: f32,
    pub stars: u8,
    pub fine_bdt: u32,
    /// Seconds elapsed since last police visual contact (cools down heat when evaded).
    pub out_of_sight_sec: f32,
}

impl WantedState {
    pub fn add_infraction(&mut self, heat_delta: f32, fine_bdt: u32) {
        self.heat = (self.heat + heat_delta).clamp(0.0, 500.0);
        self.fine_bdt = self.fine_bdt.saturating_add(fine_bdt);
        self.out_of_sight_sec = 0.0;
        self.recompute_stars();
    }

    pub fn tick(&mut self, police_has_los: bool, dt: f32) {
        if self.heat <= 0.0 {
            self.stars = 0;
            return;
        }
        if police_has_los {
            self.out_of_sight_sec = 0.0;
        } else {
            self.out_of_sight_sec += dt;
            // After evading visual sightlines for 12s, heat decays steadily
            if self.out_of_sight_sec > 12.0 {
                self.heat = (self.heat - dt * 14.0).max(0.0);
                if self.heat <= 0.0 {
                    self.fine_bdt = 0;
                }
                self.recompute_stars();
            }
        }
    }

    pub fn clear(&mut self) {
        self.heat = 0.0;
        self.stars = 0;
        self.fine_bdt = 0;
        self.out_of_sight_sec = 0.0;
    }

    #[inline]
    fn recompute_stars(&mut self) {
        self.stars = if self.heat < 15.0 {
            0
        } else if self.heat < 100.0 {
            1
        } else if self.heat < 200.0 {
            2
        } else if self.heat < 300.0 {
            3
        } else if self.heat < 400.0 {
            4
        } else {
            5
        };
    }
}

/// Switchable In-Car Radio Stations (Studio WebAudio + Optional R2 Stems).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RadioStation {
    DhakaLoFi,
    BengalFolk,
    GulshanSynth,
    PursuitPulse,
    Off,
}

impl RadioStation {
    pub const fn next(self) -> Self {
        match self {
            Self::DhakaLoFi => Self::BengalFolk,
            Self::BengalFolk => Self::GulshanSynth,
            Self::GulshanSynth => Self::PursuitPulse,
            Self::PursuitPulse => Self::Off,
            Self::Off => Self::DhakaLoFi,
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::DhakaLoFi => "dhaka_lofi",
            Self::BengalFolk => "bengal_folk",
            Self::GulshanSynth => "gulshan_synth",
            Self::PursuitPulse => "pursuit_pulse",
            Self::Off => "off",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::DhakaLoFi => "92.4 FM DHAKA LO-FI",
            Self::BengalFolk => "98.8 FM BENGAL FUSION",
            Self::GulshanSynth => "101.6 FM GULSHAN NIGHTS",
            Self::PursuitPulse => "104.2 FM ADRENALINE",
            Self::Off => "RADIO OFF",
        }
    }
}

/// Maximum safe vehicle speed (km/h) allowing the player to open the door and step out cleanly.
pub const MAX_EXIT_SPEED_KMH: f32 = 12.0;
/// Maximum interaction distance (meters) to re-enter a parked vehicle on foot.
pub const ENTER_VEHICLE_RADIUS_M: f32 = 4.4;
/// Duration of the smooth door-exit transition (`ExitingVehicle -> OnFoot`).
pub const EXIT_ANIM_DURATION_SEC: f32 = 0.50;
/// Duration of the smooth door-entry transition (`EnteringVehicle -> Driving`).
pub const ENTER_ANIM_DURATION_SEC: f32 = 0.45;

/// Persistent player profile & state inside the Dhaka open-world sandbox.
#[derive(Copy, Clone, Debug)]
pub struct PlayerProfile {
    pub mode: PlayerMode,
    pub wanted: WantedState,
    pub radio: RadioStation,
    /// Starting Bangladeshi Taka pocket balance (`৳5,000`) for Pan stalls, food carts & traffic fines.
    pub wallet_bdt: u32,
    pub stamina: f32,
}

impl Default for PlayerProfile {
    fn default() -> Self {
        Self {
            mode: PlayerMode::OnFoot,
            wanted: WantedState::default(),
            radio: RadioStation::DhakaLoFi,
            wallet_bdt: 5_000,
            stamina: 100.0,
        }
    }
}

impl PlayerProfile {
    /// Returns `true` if the player is seated inside a vehicle with the ignition running.
    #[inline]
    pub fn is_engine_running(&self) -> bool {
        matches!(self.mode, PlayerMode::Driving { engine_running: true, .. })
    }

    /// Toggles vehicle engine ignition (`I`) while seated inside a vehicle.
    pub fn toggle_ignition(&mut self) -> Option<bool> {
        if let PlayerMode::Driving { vehicle, engine_running } = self.mode {
            let next = !engine_running;
            self.mode = PlayerMode::Driving {
                vehicle,
                engine_running: next,
            };
            Some(next)
        } else {
            None
        }
    }

    /// Attempts to begin exiting the current vehicle (`F`/`E`). Rejects unsafe high-speed exits!
    pub fn try_begin_exit(&mut self, speed_kmh: f32) -> Result<Entity, &'static str> {
        match self.mode {
            PlayerMode::Driving { vehicle, .. } => {
                if speed_kmh > MAX_EXIT_SPEED_KMH {
                    Err("SLOW DOWN (< 12 KM/H) TO EXIT VEHICLE")
                } else {
                    self.mode = PlayerMode::ExitingVehicle {
                        vehicle,
                        progress: 0.0,
                    };
                    Ok(vehicle)
                }
            }
            _ => Err("NOT IN VEHICLE"),
        }
    }

    /// Attempts to enter a nearby parked vehicle while `OnFoot` (`F`/`E`).
    pub fn try_begin_enter(&mut self, vehicle: Entity, distance_m: f32) -> bool {
        if self.mode == PlayerMode::OnFoot && distance_m <= ENTER_VEHICLE_RADIUS_M {
            self.mode = PlayerMode::EnteringVehicle {
                vehicle,
                progress: 0.0,
            };
            true
        } else {
            false
        }
    }

    /// Transitions an on-foot player cleanly into a relaxed seated rest pose on a Dhaka roadside bench.
    pub fn begin_sitting(&mut self, seat_pos: Vec3, seat_yaw: f32) -> bool {
        if self.mode == PlayerMode::OnFoot {
            self.mode = PlayerMode::Sitting {
                seat_pos,
                seat_yaw,
                rest_sec: 0.0,
            };
            true
        } else {
            false
        }
    }

    /// Stands back up from a roadside bench into `PlayerMode::OnFoot`, returning the bench's world
    /// seat position & yaw so the character steps smoothly onto the footpath directly in front.
    pub fn stand_up(&mut self) -> Option<(Vec3, f32)> {
        if let PlayerMode::Sitting { seat_pos, seat_yaw, .. } = self.mode {
            self.mode = PlayerMode::OnFoot;
            Some((seat_pos, seat_yaw))
        } else {
            None
        }
    }

    /// Attempts to spend Bangladeshi Taka (`৳`) from the player's pocket wallet.
    pub fn spend_bdt(&mut self, amount: u32) -> bool {
        if self.wallet_bdt >= amount {
            self.wallet_bdt -= amount;
            true
        } else {
            false
        }
    }

    /// Updates on-foot stamina (`0.0..=100.0`): sprinting drains stamina, walking/standing recovers
    /// gently, and resting on a Dhaka park bench restores energy rapidly!
    pub fn tick_stamina(&mut self, sprinting: bool, dt: f32) {
        let delta = match self.mode {
            PlayerMode::Sitting { .. } => dt * 28.0,
            PlayerMode::OnFoot if sprinting => -dt * 14.0,
            PlayerMode::OnFoot => dt * 9.0,
            _ => dt * 16.0,
        };
        self.stamina = (self.stamina + delta).clamp(0.0, 100.0);
        if let PlayerMode::Sitting { ref mut rest_sec, .. } = self.mode {
            *rest_sec += dt;
        }
    }

    /// Advances smooth `ExitingVehicle` / `EnteringVehicle` animations, returning the newly reached
    /// terminal mode (`Some(OnFoot)` or `Some(Driving)`) on completion.
    pub fn tick_mode_transition(&mut self, dt: f32) -> Option<PlayerMode> {
        match self.mode {
            PlayerMode::ExitingVehicle { vehicle, progress } => {
                let next = progress + dt / EXIT_ANIM_DURATION_SEC;
                if next >= 1.0 {
                    self.mode = PlayerMode::OnFoot;
                    Some(self.mode)
                } else {
                    self.mode = PlayerMode::ExitingVehicle { vehicle, progress: next };
                    None
                }
            }
            PlayerMode::EnteringVehicle { vehicle, progress } => {
                let next = progress + dt / ENTER_ANIM_DURATION_SEC;
                if next >= 1.0 {
                    self.mode = PlayerMode::Driving {
                        vehicle,
                        engine_running: true,
                    };
                    Some(self.mode)
                } else {
                    self.mode = PlayerMode::EnteringVehicle { vehicle, progress: next };
                    None
                }
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day12_ignition_and_enter_exit_state_machine_enforces_speed_and_range_gates() {
        let mut ecs = hecs::World::new();
        let car = ecs.spawn(());
        let mut p = PlayerProfile {
            mode: PlayerMode::Driving {
                vehicle: car,
                engine_running: true,
            },
            ..Default::default()
        };

        // 1. Cut ignition -> PARKED (engine off!)
        assert_eq!(p.toggle_ignition(), Some(false));
        assert!(!p.is_engine_running());
        assert_eq!(p.mode.label(), "PARKED");

        // 2. High-speed exit must be safely blocked!
        assert!(p.try_begin_exit(45.0).is_err());
        assert!(p.mode.is_in_vehicle());

        // 3. Stopped exit transitions cleanly: Driving -> ExitingVehicle -> OnFoot
        assert_eq!(p.try_begin_exit(2.5), Ok(car));
        assert_eq!(p.mode.label(), "EXITING");
        assert!(p.tick_mode_transition(0.25).is_none());
        let reached = p.tick_mode_transition(0.30);
        assert_eq!(reached, Some(PlayerMode::OnFoot));
        assert_eq!(p.mode.label(), "ON FOOT");

        // 4. Out-of-range re-entry rejected; in-range transitions EnteringVehicle -> Driving (engine ON!)
        assert!(!p.try_begin_enter(car, 8.5));
        assert_eq!(p.mode, PlayerMode::OnFoot);
        assert!(p.try_begin_enter(car, 2.2));
        assert_eq!(p.mode.label(), "ENTERING");
        let back = p.tick_mode_transition(0.50);
        assert_eq!(
            back,
            Some(PlayerMode::Driving {
                vehicle: car,
                engine_running: true
            })
        );
        assert!(p.is_engine_running());
    }
}
