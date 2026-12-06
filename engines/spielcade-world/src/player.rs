//! Third-Person Player Mode State Machine, Police Wanted Heat & In-Car Radio Controller.

use hecs::Entity;

/// Seamless Driving <-> On-Foot <-> Arrested state machine for the player character.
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
            Self::EnteringVehicle { .. } => "ENTERING",
            Self::Arrested { .. } => "BUSTED",
        }
    }

    #[inline]
    pub fn is_in_vehicle(&self) -> bool {
        matches!(self, Self::Driving { .. })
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
