//! Per-triangle physical surface properties driving Pacejka tire grip,
//! rolling resistance, suspension curb chatter, and VFX/audio feedback.

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SurfaceMaterial {
    WetAsphalt = 0,
    StandingPuddle = 1,
    ApexCurb = 2,
    GravelShoulder = 3,
    SteelGuardrail = 4,
}

#[derive(Copy, Clone, Debug)]
pub struct SurfaceProperties {
    pub grip_mul: f32,
    pub rolling_drag: f32,
    pub bump_amplitude: f32,
    pub bump_frequency: f32,
    pub spray_intensity: f32,
}

impl SurfaceMaterial {
    #[inline]
    pub const fn properties(self) -> SurfaceProperties {
        match self {
            Self::WetAsphalt => SurfaceProperties {
                grip_mul: 1.00,
                rolling_drag: 0.015,
                bump_amplitude: 0.0,
                bump_frequency: 0.0,
                spray_intensity: 0.35,
            },
            Self::StandingPuddle => SurfaceProperties {
                grip_mul: 0.74,
                rolling_drag: 0.055,
                bump_amplitude: 0.0,
                bump_frequency: 0.0,
                spray_intensity: 1.0,
            },
            Self::ApexCurb => SurfaceProperties {
                grip_mul: 0.90,
                rolling_drag: 0.025,
                bump_amplitude: 0.048,
                bump_frequency: 11.5,
                spray_intensity: 0.15,
            },
            Self::GravelShoulder => SurfaceProperties {
                grip_mul: 0.56,
                rolling_drag: 0.140,
                bump_amplitude: 0.032,
                bump_frequency: 16.0,
                spray_intensity: 0.10,
            },
            Self::SteelGuardrail => SurfaceProperties {
                grip_mul: 0.25,
                rolling_drag: 0.080,
                bump_amplitude: 0.0,
                bump_frequency: 0.0,
                spray_intensity: 0.0,
            },
        }
    }
}
