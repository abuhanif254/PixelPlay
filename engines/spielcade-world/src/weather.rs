//! Real-Time 24-Hour Celestial Clock & Dynamic Dhaka Weather State Machine.

use glam::Vec3;

/// Continuous 24-hour game clock driving sun/moon direction, sky scattering, and Dhaka night lighting.
#[derive(Copy, Clone, Debug)]
pub struct WorldClock {
    /// Hours in `[0.0, 24.0)` — default `16.4` (warm Dhaka golden afternoon!).
    pub time_of_day_hours: f32,
    /// In-game minutes advancing per real second (`1.0` => 24 real minutes per full day/night cycle).
    pub minutes_per_real_sec: f32,
}

impl Default for WorldClock {
    fn default() -> Self {
        Self {
            time_of_day_hours: 16.4,
            minutes_per_real_sec: 0.4,
        }
    }
}

impl WorldClock {
    pub fn tick(&mut self, dt: f32) {
        self.time_of_day_hours =
            (self.time_of_day_hours + (self.minutes_per_real_sec * dt) / 60.0).rem_euclid(24.0);
    }

    /// Returns normalized world-space sun direction (`y > 0` daytime, `y < 0` night).
    pub fn sun_direction(&self) -> Vec3 {
        // 06:00 sunrise (0 rad), 12:00 zenith (PI/2), 18:00 sunset (PI)
        let angle = ((self.time_of_day_hours - 6.0) / 24.0) * std::f32::consts::TAU;
        Vec3::new(angle.cos() * 0.86, angle.sin(), 0.48).normalize_or_zero()
    }

    /// True during dusk, night, and early dawn (`18:15..05:45`) when Dhaka streetlights & stall bulbs ignite.
    #[inline]
    pub fn night_lights_factor(&self) -> f32 {
        let h = self.time_of_day_hours;
        if !(5.5..=18.8).contains(&h) {
            1.0
        } else if h > 17.5 {
            ((h - 17.5) / 1.3).clamp(0.0, 1.0)
        } else if h < 6.5 {
            ((6.5 - h) / 1.0).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

/// Dynamic tropical Dhaka weather cycle.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WeatherKind {
    ClearSunny,
    GoldenHaze,
    TropicalClouds,
    MonsoonRain,
    Clearing,
}

impl WeatherKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::ClearSunny => "SUNNY",
            Self::GoldenHaze => "GOLDEN HAZE",
            Self::TropicalClouds => "CLOUDY",
            Self::MonsoonRain => "MONSOON RAIN",
            Self::Clearing => "CLEARING",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::ClearSunny => Self::GoldenHaze,
            Self::GoldenHaze => Self::TropicalClouds,
            Self::TropicalClouds => Self::MonsoonRain,
            Self::MonsoonRain => Self::Clearing,
            Self::Clearing => Self::ClearSunny,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct WeatherSystem {
    pub current: WeatherKind,
    pub phase_timer_sec: f32,
    pub phase_duration_sec: f32,
    /// `[0..1]` animated surface puddle wetness feeding PBR asphalt roughness & Rapier3D tire grip.
    pub road_wetness: f32,
    /// `[0..1]` active raindrop density.
    pub rain_intensity: f32,
    /// `[0..1]` sky cloud coverage.
    pub cloud_cover: f32,
    /// Horizontal world wind vector `(wx, wz)` driving GPU tree & roadside banner vertex sway.
    pub wind_xz: [f32; 2],
}

impl Default for WeatherSystem {
    fn default() -> Self {
        Self {
            current: WeatherKind::GoldenHaze,
            phase_timer_sec: 0.0,
            phase_duration_sec: 95.0,
            road_wetness: 0.18,
            rain_intensity: 0.0,
            cloud_cover: 0.34,
            wind_xz: [1.4, 0.7],
        }
    }
}

impl WeatherSystem {
    pub fn tick(&mut self, dt: f32) {
        self.phase_timer_sec += dt;
        if self.phase_timer_sec >= self.phase_duration_sec {
            self.phase_timer_sec = 0.0;
            self.current = self.current.next();
        }

        let (target_rain, target_wet, target_cloud, target_wind) = match self.current {
            WeatherKind::ClearSunny => (0.0_f32, 0.04_f32, 0.18_f32, [1.1_f32, 0.5_f32]),
            WeatherKind::GoldenHaze => (0.0, 0.15, 0.34, [1.5, 0.8]),
            WeatherKind::TropicalClouds => (0.08, 0.32, 0.72, [2.8, 1.4]),
            WeatherKind::MonsoonRain => (1.0, 0.94, 0.95, [5.2, 2.9]),
            WeatherKind::Clearing => (0.12, 0.52, 0.48, [2.1, 1.1]),
        };

        let blend = (dt * 0.25).min(1.0);
        self.rain_intensity += (target_rain - self.rain_intensity) * blend;
        self.road_wetness += (target_wet - self.road_wetness) * (dt * 0.14).min(1.0);
        self.cloud_cover += (target_cloud - self.cloud_cover) * blend;
        self.wind_xz[0] += (target_wind[0] - self.wind_xz[0]) * blend;
        self.wind_xz[1] += (target_wind[1] - self.wind_xz[1]) * blend;
    }
}
