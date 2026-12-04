use glam::Vec3;
use spielcade_engine::ParticleVertex;

use crate::physics::VehicleState;

#[derive(Clone, Copy)]
struct SparkParticle {
    pos: Vec3,
    vel: Vec3,
    life: f32,
    max_life: f32,
    size: f32,
    color: [f32; 3],
    is_spray: bool,
}

#[derive(Clone, Copy)]
struct TrailNode {
    left: Vec3,
    right: Vec3,
    color: [f32; 3],
    intensity: f32,
}

const TRAIL_LEN: usize = 24;
const RAIN_COUNT: usize = 160;

/// Zero-allocation pooled 3D VFX system emitting:
/// - Fiery HDR golden-orange drift sparks
/// - Wet-asphalt tire mist spray
/// - Glowing crimson/cyan tail-light laser ribbons
/// - Diagonal monsoon rain streaks around the camera
pub struct CyberVfxSystem {
    particles: Vec<SparkParticle>,
    trail: Vec<TrailNode>,
    trail_sample_acc: f32,
    rng_state: u32,
    pub vertices: Vec<ParticleVertex>,
}

impl CyberVfxSystem {
    pub fn new() -> Self {
        Self {
            particles: Vec::with_capacity(320),
            trail: Vec::with_capacity(TRAIL_LEN),
            trail_sample_acc: 0.0,
            rng_state: 0x9E37_79B9,
            vertices: Vec::with_capacity(4800),
        }
    }

    pub fn reset(&mut self) {
        self.particles.clear();
        self.trail.clear();
        self.trail_sample_acc = 0.0;
    }

    #[inline]
    fn rand01(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        (x as f32) / (u32::MAX as f32)
    }

    pub fn step(&mut self, car: &VehicleState, dt: f32) {
        let fwd = Vec3::new(car.yaw.sin(), 0.0, car.yaw.cos());
        let right = Vec3::new(-car.yaw.cos(), 0.0, car.yaw.sin());
        let speed_ratio = (car.speed_ms / 85.0).clamp(0.0, 1.0);

        // 1. Update existing sparks & tire mist spray
        let mut i = 0;
        while i < self.particles.len() {
            let p = &mut self.particles[i];
            p.life -= dt;
            if p.life <= 0.0 {
                self.particles.swap_remove(i);
                continue;
            }
            if p.is_spray {
                p.vel *= (1.0 - dt * 2.2).max(0.0);
                p.vel.y += 1.4 * dt;
                p.size += dt * 1.1;
            } else {
                p.vel.y -= 18.0 * dt; // Gravity pulls sparks down to wet asphalt
                p.vel *= (1.0 - dt * 0.9).max(0.0);
                if p.pos.y < car.pos.y + 0.05 && p.vel.y < 0.0 {
                    p.vel.y = -p.vel.y * 0.35; // Spark bounce off wet road!
                }
            }
            p.pos += p.vel * dt;
            i += 1;
        }

        // 2. Emit fiery golden-orange HDR drift sparks from rear tires & exact Rapier3D barrier contact points!
        if let Some(impact_pt) = car.last_impact_pos {
            let impact_n = car.last_impact_normal;
            for _ in 0..12 {
                if self.particles.len() >= 280 {
                    break;
                }
                let jitter = Vec3::new(
                    (self.rand01() - 0.5) * 4.5,
                    1.8 + self.rand01() * 5.2,
                    (self.rand01() - 0.5) * 4.5,
                );
                let vel = -fwd * (8.0 + car.speed_ms * 0.35) + impact_n * (5.5 + self.rand01() * 6.0) + jitter;
                let hot = self.rand01();
                let life = 0.28 + self.rand01() * 0.36;
                let size = 0.12 + self.rand01() * 0.11;
                self.particles.push(SparkParticle {
                    pos: impact_pt + impact_n * 0.15,
                    vel,
                    life,
                    max_life: 0.64,
                    size,
                    color: [3.8, 1.55 + hot * 1.2, 0.25 + hot * 0.35],
                    is_spray: false,
                });
            }
        } else if (car.is_drifting || car.shake_impulse > 0.25) && car.speed_ms > 20.0 {
            let burst = if car.shake_impulse > 0.35 { 8 } else { 5 };
            for _ in 0..burst {
                if self.particles.len() >= 280 {
                    break;
                }
                let side = if self.rand01() > 0.5 { 0.96 } else { -0.96 };
                let spawn = car.pos - fwd * 1.55 + right * side + Vec3::Y * 0.14;
                let spread_x = (self.rand01() - 0.5) * 9.0;
                let spread_y = 1.6 + self.rand01() * 4.5;
                let back_speed = 9.0 + self.rand01() * 14.0 + car.speed_ms * 0.25;
                let vel = -fwd * back_speed + right * (spread_x - car.slip_angle * 8.0) + Vec3::Y * spread_y;
                let hot = self.rand01();
                let life = 0.28 + self.rand01() * 0.34;
                let size = 0.11 + self.rand01() * 0.10;
                self.particles.push(SparkParticle {
                    pos: spawn,
                    vel,
                    life,
                    max_life: 0.62,
                    size,
                    color: [3.2, 1.25 + hot * 1.1, 0.25 + hot * 0.3], // Blazing HDR orange-gold!
                    is_spray: false,
                });
            }
        }

        // 3. Emit monsoon wet-asphalt & standing puddle tire spray plumes behind rear wheels
        if car.speed_ms > 18.0 {
            let spray_count = if car.on_puddle {
                5
            } else if car.is_drifting {
                3
            } else {
                1
            };
            for _ in 0..spray_count {
                if self.particles.len() >= 300 {
                    break;
                }
                let side = if self.rand01() > 0.5 { 1.0 } else { -1.0 };
                let spawn = car.pos - fwd * 1.75 + right * side + Vec3::Y * 0.22;
                let vel = -fwd * (5.0 + speed_ratio * 10.0)
                    + right * ((self.rand01() - 0.5) * 3.5)
                    + Vec3::Y * (1.2 + self.rand01() * 1.8);
                let life = 0.35 + self.rand01() * 0.28;
                self.particles.push(SparkParticle {
                    pos: spawn,
                    vel,
                    life,
                    max_life: 0.63,
                    size: 0.42 + speed_ratio * 0.35,
                    color: [0.30, 0.44, 0.58], // Cool misty rain spray
                    is_spray: true,
                });
            }
        }

        // 4. Record glowing crimson/cyan tail-light laser trail ribbon behind lightbar
        self.trail_sample_acc += dt;
        if self.trail_sample_acc >= 0.022 && car.speed_ms > 12.0 {
            self.trail_sample_acc = 0.0;
            let rear_l = car.pos - fwd * 2.38 - right * 0.84 + Vec3::Y * 0.72;
            let rear_r = car.pos - fwd * 2.38 + right * 0.84 + Vec3::Y * 0.72;
            let (col, intensity) = if car.is_boosting {
                ([0.25, 2.8, 3.4], 0.92)
            } else {
                ([3.4, 0.28, 0.58], 0.52 + speed_ratio * 0.42)
            };
            self.trail.push(TrailNode {
                left: rear_l,
                right: rear_r,
                color: col,
                intensity,
            });
            if self.trail.len() > TRAIL_LEN {
                self.trail.remove(0);
            }
        } else if car.speed_ms <= 6.0 && !self.trail.is_empty() {
            self.trail.remove(0);
        }
    }

    /// Rebuilds the single-draw-call additive particle vertex buffer for this frame.
    pub fn build_vertices(&mut self, cam_eye: Vec3, cam_target: Vec3, elapsed_sec: f32, speed_ms: f32) {
        self.vertices.clear();
        let cam_fwd = (cam_target - cam_eye).normalize_or_zero();
        let cam_right = cam_fwd.cross(Vec3::Y).normalize_or_zero();
        let cam_up = cam_right.cross(cam_fwd).normalize_or_zero();

        // A. Glowing Twin Tail-Light Ribbons (2 sleek trails streaming from left & right tail bar edges)
        if self.trail.len() >= 2 {
            let n = self.trail.len();
            for i in 0..(n - 1) {
                let a = self.trail[i];
                let b = self.trail[i + 1];
                let fade_a = (i as f32 / n as f32).powi(2) * a.intensity;
                let fade_b = ((i + 1) as f32 / n as f32).powi(2) * b.intensity;

                // Left tail ribbon & Right tail ribbon
                let half_h = 0.075_f32;
                for &(pa, pb) in &[(a.left, b.left), (a.right, b.right)] {
                    let up_off = Vec3::Y * half_h;
                    push_quad(
                        &mut self.vertices,
                        pa - up_off,
                        pa + up_off,
                        pb + up_off,
                        pb - up_off,
                        [a.color[0], a.color[1], a.color[2], fade_a * 0.72],
                        [b.color[0], b.color[1], b.color[2], fade_b * 0.72],
                    );
                }
            }
        }

        // B. Drift Sparks (velocity-stretched fiery HDR streaks) & Wet Tire Spray Mist
        for p in &self.particles {
            let t = (p.life / p.max_life).clamp(0.0, 1.0);
            if p.is_spray {
                let half = p.size * 0.5;
                let rx = cam_right * half;
                let ry = cam_up * half;
                let c = [p.color[0], p.color[1], p.color[2], t * 0.24];
                push_quad(
                    &mut self.vertices,
                    p.pos - rx - ry,
                    p.pos + rx - ry,
                    p.pos + rx + ry,
                    p.pos - rx + ry,
                    c,
                    c,
                );
            } else {
                // Stretch spark along its velocity vector for authentic high-shutter camera streak!
                let v_dir = p.vel.normalize_or_zero();
                let streak_len = (p.vel.length() * 0.042).clamp(0.22, 1.45);
                let side = v_dir.cross(cam_fwd).normalize_or_zero() * (p.size * 0.45);
                let head = p.pos + v_dir * (streak_len * 0.3);
                let tail = p.pos - v_dir * (streak_len * 0.7);
                let col_head = [p.color[0], p.color[1], p.color[2], t];
                let col_tail = [p.color[0] * 0.7, p.color[1] * 0.35, 0.1, t * 0.15];
                push_quad(
                    &mut self.vertices,
                    tail - side,
                    tail + side,
                    head + side,
                    head - side,
                    col_tail,
                    col_head,
                );
            }
        }

        // C. Atmospheric Monsoon Rain Streaks around the camera frustum
        let speed_factor = (speed_ms / 80.0).clamp(0.0, 1.0);
        let rain_slant = (Vec3::new(-0.18, -1.0, 0.0) - cam_fwd * (0.28 + speed_factor * 0.45)).normalize();
        let rain_side = rain_slant.cross(cam_fwd).normalize_or_zero() * 0.014;
        let rain_len = 0.75 + speed_factor * 0.55;

        for i in 0..RAIN_COUNT {
            let fi = i as f32;
            // Deterministic toroidal rain volume centered around camera eye
            let rx = ((fi * 17.31).sin() * 43758.545).fract().abs() * 24.0 - 12.0;
            let rz = ((fi * 29.73).cos() * 29183.123).fract().abs() * 24.0 + 2.5;
            let fall_phase = (((fi * 11.17).sin() * 12345.67).fract().abs() + elapsed_sec * 1.85) % 1.0;
            let ry = 10.5 - fall_phase * 14.0;

            let drop_pos = cam_eye + cam_fwd * rz + cam_right * rx + Vec3::Y * ry;
            let top = drop_pos - rain_slant * (rain_len * 0.5);
            let bot = drop_pos + rain_slant * (rain_len * 0.5);
            let col = [0.55, 0.78, 0.98, 0.22];
            push_quad(
                &mut self.vertices,
                top - rain_side,
                top + rain_side,
                bot + rain_side,
                bot - rain_side,
                col,
                col,
            );
        }
    }
}

#[inline]
fn push_quad(
    out: &mut Vec<ParticleVertex>,
    p0: Vec3,
    p1: Vec3,
    p2: Vec3,
    p3: Vec3,
    c0: [f32; 4],
    c1: [f32; 4],
) {
    let v0 = ParticleVertex { position: p0.to_array(), uv: [0.0, 0.0], color: c0 };
    let v1 = ParticleVertex { position: p1.to_array(), uv: [1.0, 0.0], color: c0 };
    let v2 = ParticleVertex { position: p2.to_array(), uv: [1.0, 1.0], color: c1 };
    let v3 = ParticleVertex { position: p3.to_array(), uv: [0.0, 1.0], color: c1 };
    out.extend_from_slice(&[v0, v1, v2, v0, v2, v3]);
}
