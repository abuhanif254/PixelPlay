//! Spielcade 2.0 — Shared Polyglot WASM ABI (`spielcade_abi_v1`)
//!
//! Guarantees bit-exact parity between Rust (`spielcade-abi`), C++20 (`spielcade_abi.hpp`),
//! and TypeScript (`@spielcade/wasm-abi`) for deterministic run telemetry verification,
//! zero-allocation input handling, and 60fps telemetry reporting.

/// Bitmask input state updated without heap allocations inside the 60fps loop.
#[derive(Debug, Default, Clone, Copy)]
pub struct InputState {
    pub bits: u32,
    pub just_pressed_bits: u32,
    pub steer_axis: f32,
    pub throttle_axis: f32,
    pub pointer_dx: f32,
    pub pointer_dy: f32,
}

impl InputState {
    pub const KEY_UP: u32 = 1 << 0;
    pub const KEY_DOWN: u32 = 1 << 1;
    pub const KEY_LEFT: u32 = 1 << 2;
    pub const KEY_RIGHT: u32 = 1 << 3;
    pub const KEY_BOOST: u32 = 1 << 4;
    pub const KEY_DRIFT: u32 = 1 << 5;
    pub const KEY_ACTION: u32 = 1 << 6;
    // Spielcade Engine v3.0 — Open-World Sandbox Controls (Dhaka Horizon)
    pub const KEY_EXIT_ENTER: u32 = 1 << 7;  // KeyF (enter/exit vehicle)
    pub const KEY_IGNITION: u32 = 1 << 8;    // KeyI (engine start/stop)
    pub const KEY_HORN: u32 = 1 << 9;        // KeyH (car horn / pedestrian alert)
    pub const KEY_RADIO_NEXT: u32 = 1 << 10; // Tab / KeyN (switch in-car radio)
    pub const KEY_CAMERA: u32 = 1 << 11;     // KeyC (cycle driving/foot camera)
    pub const KEY_MAP: u32 = 1 << 12;        // KeyM (toggle city minimap)
    pub const KEY_ORBIT_LEFT: u32 = 1 << 13; // KeyQ (on-foot orbit camera left)
    pub const KEY_ORBIT_RIGHT: u32 = 1 << 14;// KeyG / BracketRight (orbit camera right)
    pub const KEY_TIME_SKIP: u32 = 1 << 15;  // KeyL (cycle 24h Dhaka lighting: Day/Dusk/Night)

    pub fn set_key_code(&mut self, code: &str, pressed: bool) {
        let mask = match code {
            "KeyW" | "ArrowUp" => Self::KEY_UP,
            "KeyS" | "ArrowDown" => Self::KEY_DOWN,
            "KeyA" | "ArrowLeft" => Self::KEY_LEFT,
            "KeyD" | "ArrowRight" => Self::KEY_RIGHT,
            "ShiftLeft" | "ShiftRight" => Self::KEY_BOOST,
            "Space" => Self::KEY_DRIFT,
            "KeyE" | "Enter" => Self::KEY_ACTION,
            "KeyF" => Self::KEY_EXIT_ENTER,
            "KeyI" => Self::KEY_IGNITION,
            "KeyH" => Self::KEY_HORN,
            "Tab" | "KeyN" => Self::KEY_RADIO_NEXT,
            "KeyC" => Self::KEY_CAMERA,
            "KeyM" => Self::KEY_MAP,
            "KeyQ" => Self::KEY_ORBIT_LEFT,
            "KeyG" => Self::KEY_ORBIT_RIGHT,
            "KeyL" => Self::KEY_TIME_SKIP,
            _ => 0,
        };
        if mask != 0 {
            if pressed {
                if (self.bits & mask) == 0 {
                    self.just_pressed_bits |= mask;
                }
                self.bits |= mask;
            } else {
                self.bits &= !mask;
            }
        }
    }

    #[inline]
    pub fn take_just_pressed(&mut self, mask: u32) -> bool {
        let hit = (self.just_pressed_bits & mask) != 0;
        self.just_pressed_bits &= !mask;
        hit
    }

    #[inline]
    pub fn clear_just_pressed(&mut self) {
        self.just_pressed_bits = 0;
    }

    #[inline]
    pub fn is_down(&self, mask: u32) -> bool {
        (self.bits & mask) != 0
    }

    #[inline]
    pub fn steer(&self) -> f32 {
        let digital = (if self.is_down(Self::KEY_RIGHT) { 1.0 } else { 0.0 })
            - (if self.is_down(Self::KEY_LEFT) { 1.0 } else { 0.0 });
        if digital != 0.0 {
            digital
        } else {
            self.steer_axis
        }
    }

    #[inline]
    pub fn throttle(&self) -> f32 {
        let digital = (if self.is_down(Self::KEY_UP) { 1.0 } else { 0.0 })
            - (if self.is_down(Self::KEY_DOWN) { 1.0 } else { 0.0 });
        if digital != 0.0 {
            digital
        } else {
            self.throttle_axis
        }
    }

    #[inline]
    pub fn set_gamepad(&mut self, steer: f32, throttle: f32, drift: bool, boost: bool) {
        self.steer_axis = steer.clamp(-1.0, 1.0);
        self.throttle_axis = throttle.clamp(-1.0, 1.0);
        if drift {
            self.bits |= Self::KEY_DRIFT;
        } else {
            self.bits &= !Self::KEY_DRIFT;
        }
        if boost {
            self.bits |= Self::KEY_BOOST;
        } else {
            self.bits &= !Self::KEY_BOOST;
        }
    }

    #[inline]
    pub fn consume_pointer_delta(&mut self) -> (f32, f32) {
        let out = (self.pointer_dx, self.pointer_dy);
        self.pointer_dx = 0.0;
        self.pointer_dy = 0.0;
        out
    }
}

/// Telemetry snapshot mirrored to `<WasmGameHost />` HUD & Live Competitive Rail.
#[derive(Debug, Default, Clone, Copy)]
pub struct TelemetrySnapshot {
    pub fps: u32,
    pub frame_time_ms: f32,
    pub score: u32,
    pub speed_kmh: f32,
    pub drift_multiplier: f32,
    pub checkpoints: u32,
    pub render_scale: f32,
}

/// Computes the deterministic run verification digest matching TypeScript's
/// `computeDeterministicRunDigest` in `@spielcade/wasm-abi` and C++ `spielcade_abi.hpp`
/// bit-for-bit.
pub fn compute_deterministic_run_digest(
    slug: &str,
    run_seed: u64,
    score: u64,
    duration_ms: u64,
    checkpoints: u64,
) -> String {
    let input = format!("{slug}|{run_seed}|{score}|{duration_ms}|{checkpoints}");
    let bytes = input.as_bytes();
    let len = bytes.len() as u32;

    let mut h1: u32 = 0xdeadbeef ^ len;
    let mut h2: u32 = 0x41c6ce57 ^ len;

    for &b in bytes {
        let ch = b as u32;
        h1 = (h1 ^ ch).wrapping_mul(2654435761);
        h2 = (h2 ^ ch).wrapping_mul(1597334677);
    }

    h1 = (h1 ^ (h1 >> 16))
        .wrapping_mul(2246822507)
        ^ (h2 ^ (h2 >> 13)).wrapping_mul(3266489909);
    h2 = (h2 ^ (h2 >> 16))
        .wrapping_mul(2246822507)
        ^ (h1 ^ (h1 >> 13)).wrapping_mul(3266489909);

    format!("v1_{h2:08x}{h1:08x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digest_is_deterministic_and_tamper_sensitive() {
        let a = compute_deterministic_run_digest("cyber-canyon-drift", 12345, 48200, 62400, 14);
        let b = compute_deterministic_run_digest("cyber-canyon-drift", 12345, 48200, 62400, 14);
        let c = compute_deterministic_run_digest("cyber-canyon-drift", 12345, 48201, 62400, 14);

        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(a, "v1_eafe91b0bf99ef1b");
        assert!(a.starts_with("v1_"));
        assert_eq!(a.len(), 19);
    }

    #[test]
    fn input_state_tracks_steering_without_allocations() {
        let mut input = InputState::default();
        input.set_key_code("KeyD", true);
        assert_eq!(input.steer(), 1.0);
        input.set_key_code("KeyA", true);
        assert_eq!(input.steer(), 0.0);
        input.set_key_code("KeyD", false);
        assert_eq!(input.steer(), -1.0);

        // Verify v3.0 open-world edge-triggered toggle keys
        input.set_key_code("KeyF", true);
        input.set_key_code("KeyF", true); // repeat keydown must not re-fire
        assert!(input.take_just_pressed(InputState::KEY_EXIT_ENTER));
        assert!(!input.take_just_pressed(InputState::KEY_EXIT_ENTER));
        input.set_key_code("KeyI", true);
        assert!(input.take_just_pressed(InputState::KEY_IGNITION));
        input.set_key_code("KeyN", true);
        assert!(input.take_just_pressed(InputState::KEY_RADIO_NEXT));
    }

    #[test]
    fn pbr_wgsl_shader_avoids_invalid_wgsl_constructs() {
        let shaders = [
            ("sky_shader.wgsl", include_str!("../../spielcade-engine/src/sky_shader.wgsl")),
            ("pbr_shader.wgsl", include_str!("../../spielcade-engine/src/pbr_shader.wgsl")),
            ("particle_shader.wgsl", include_str!("../../spielcade-engine/src/particle_shader.wgsl")),
            ("post_process.wgsl", include_str!("../../spielcade-engine/src/post_process.wgsl")),
            ("mipmap.wgsl", include_str!("../../spielcade-engine/src/mipmap.wgsl")),
            ("shadow_shader.wgsl", include_str!("../../spielcade-engine/src/shadow_shader.wgsl")),
            ("ibl_bake.wgsl", include_str!("../../spielcade-engine/src/ibl_bake.wgsl")),
        ];
        for (name, wgsl) in shaders {
            // WGSL does not allow Rust-style `if` expressions (`let x = if (...)`)
            assert!(
                !wgsl.contains("= if (") && !wgsl.contains("= if{"),
                "{name} must not use Rust if-expression syntax"
            );
            assert!(!wgsl.contains("smoothstep(0.068, 0.042"), "{name} inverted smoothstep");
            assert!(!wgsl.contains("smoothstep(0.994, 0.978"), "{name} inverted smoothstep");
            assert!(!wgsl.contains("pow((u - 0.30)"), "{name} negative pow base");
            assert_eq!(
                wgsl.matches('{').count(),
                wgsl.matches('}').count(),
                "{name} must have balanced curly braces"
            );
            assert_eq!(
                wgsl.matches('(').count(),
                wgsl.matches(')').count(),
                "{name} must have balanced parentheses"
            );
        }
        // Milestone 1 & 3 performance + lighting guards
        let pbr = include_str!("../../spielcade-engine/src/pbr_shader.wgsl");
        assert!(!pbr.contains("fn fbm2("), "pbr_shader.wgsl must not execute procedural fbm2 per pixel");
        assert!(pbr.contains("textureSample(t_normal"), "pbr_shader.wgsl must sample tangent normal map");
        assert!(pbr.contains("textureSample(t_orm"), "pbr_shader.wgsl must sample packed ORM map");
        assert!(pbr.contains("textureSampleCompareLevel"), "pbr_shader.wgsl must sample 2-cascade PCF shadow map");
        assert!(pbr.contains("t_prefilter"), "pbr_shader.wgsl must sample Split-Sum prefiltered IBL cubemap");
        assert!(pbr.contains("t_brdf_lut"), "pbr_shader.wgsl must sample 2D BRDF LUT");
        // Milestone 4 GPU Hardware Instancing guards
        assert!(pbr.contains("fn vs_instanced("), "pbr_shader.wgsl must expose vs_instanced entry point");
        let shadow = include_str!("../../spielcade-engine/src/shadow_shader.wgsl");
        assert!(
            shadow.contains("fn vs_shadow_instanced("),
            "shadow_shader.wgsl must expose vs_shadow_instanced entry point"
        );
        // Milestone 5 Skidmark Decal & Volumetric Smoke shader guards
        let particle = include_str!("../../spielcade-engine/src/particle_shader.wgsl");
        assert!(particle.contains("fn fs_skidmark("), "particle_shader.wgsl must expose fs_skidmark");
        assert!(particle.contains("fn fs_smoke("), "particle_shader.wgsl must expose fs_smoke");
        // Engine v3.0 Phase 0 Day 4 — Alpha-Blended Fresnel Glass & Global Environment Uniform guards
        assert!(pbr.contains("fn fs_alpha_glass("), "pbr_shader.wgsl must expose fs_alpha_glass");
        assert!(pbr.contains("fn apply_wind_sway("), "pbr_shader.wgsl must expose apply_wind_sway");
        // Phase 1 Day 6 & Day 8 — Dhaka Urban Road Markings (12), Striped Footpath Curb (13), Textured Wind Foliage (14)
        assert!(pbr.contains("mode > 11.5 && mode < 12.5"), "pbr_shader.wgsl must expose Dhaka Road Mode 12.0");
        assert!(pbr.contains("mode > 12.5 && mode < 13.5"), "pbr_shader.wgsl must expose Dhaka Footpath Mode 13.0");
        assert!(pbr.contains("mode > 13.5 && mode < 14.5"), "pbr_shader.wgsl must expose Dhaka Wind Foliage Mode 14.0");
        let sky = include_str!("../../spielcade-engine/src/sky_shader.wgsl");
        for (name, wgsl) in [
            ("pbr_shader.wgsl", pbr),
            ("sky_shader.wgsl", sky),
            ("particle_shader.wgsl", particle),
        ] {
            assert!(wgsl.contains("wind_env: vec4<f32>"), "{name} FrameUniforms must declare wind_env");
            assert!(wgsl.contains("sun_dir_cloud: vec4<f32>"), "{name} FrameUniforms must declare sun_dir_cloud");
            assert!(wgsl.contains("sun_color_night: vec4<f32>"), "{name} FrameUniforms must declare sun_color_night");
        }
    }
}
