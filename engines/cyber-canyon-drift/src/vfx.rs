use std::collections::VecDeque;

use glam::Vec3;
use spielcade_engine::ParticleVertex;
use spielcade_physics::SurfaceMaterial;

use crate::physics::VehicleState;

#[derive(Clone, Copy)]
struct SparkParticle {
    pos: Vec3,
    vel: Vec3,
    life: f32,
    max_life: f32,
    size: f32,
    color: [f32; 3],
}

#[derive(Clone, Copy)]
struct SmokeParticle {
    pos: Vec3,
    vel: Vec3,
    life: f32,
    max_life: f32,
    size: f32,
    grow_rate: f32,
    color: [f32; 3],
    base_alpha: f32,
}

#[derive(Clone, Copy)]
struct TrailNode {
    left: Vec3,
    right: Vec3,
    color: [f32; 3],
    intensity: f32,
}

#[derive(Clone, Copy)]
struct SkidAnchor {
    left: Vec3,
    right: Vec3,
    center: Vec3,
    color: [f32; 3],
    alpha: f32,
    v_dist: f32,
}

#[derive(Clone, Copy)]
struct SkidQuad {
    a_left: Vec3,
    a_right: Vec3,
    b_left: Vec3,
    b_right: Vec3,
    color_a: [f32; 3],
    color_b: [f32; 3],
    alpha_a: f32,
    alpha_b: f32,
    v_a: f32,
    v_b: f32,
}

const TRAIL_LEN: usize = 24;
const MAX_SKID_QUADS: usize = 2200; // ~550m of persistent 4-wheel rubber skidmarks in 1 draw call!
const MAX_SMOKE_PARTICLES: usize = 360;

/// Milestone 5 Zero-Allocation Pooled 3D VFX & Persistent Decal System:
/// 1. Persistent terrain-conforming 3D Tire Skidmark Ribbons (`decal_vertices`, Alpha-Blended)
/// 2. Volumetric Soft Alpha-Blended Drift Tire Smoke & Rain Rooster Spray (`smoke_vertices`)
/// 3. Fiery HDR Drift & Barrier Contact Sparks, Tail Laser Trails & Monsoon Rain (`vertices`, Additive)
pub struct CyberVfxSystem {
    sparks: Vec<SparkParticle>,
    smoke: Vec<SmokeParticle>,
    trail: Vec<TrailNode>,
    trail_sample_acc: f32,
    skid_quads: VecDeque<SkidQuad>,
    skid_anchors: [Option<SkidAnchor>; 4],
    skid_dirty: bool,
    rng_state: u32,
    pub decal_vertices: Vec<ParticleVertex>,
    pub smoke_vertices: Vec<ParticleVertex>,
    pub vertices: Vec<ParticleVertex>,
}

impl CyberVfxSystem {
    pub fn new() -> Self {
        Self {
            sparks: Vec::with_capacity(300),
            smoke: Vec::with_capacity(MAX_SMOKE_PARTICLES),
            trail: Vec::with_capacity(TRAIL_LEN),
            trail_sample_acc: 0.0,
            skid_quads: VecDeque::with_capacity(MAX_SKID_QUADS),
            skid_anchors: [None; 4],
            skid_dirty: true,
            rng_state: 0x9E37_79B9,
            decal_vertices: Vec::with_capacity(MAX_SKID_QUADS * 6),
            smoke_vertices: Vec::with_capacity(MAX_SMOKE_PARTICLES * 6),
            vertices: Vec::with_capacity(4800),
        }
    }

    pub fn reset(&mut self) {
        self.sparks.clear();
        self.smoke.clear();
        self.trail.clear();
        self.trail_sample_acc = 0.0;
        self.skid_quads.clear();
        self.skid_anchors = [None; 4];
        self.skid_dirty = true;
        self.decal_vertices.clear();
        self.smoke_vertices.clear();
        self.vertices.clear();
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

    pub fn spawn_collision_sparks(&mut self, pos: Vec3) {
        for _ in 0..16 {
            if self.sparks.len() >= 280 {
                break;
            }
            let vx = (self.rand01() - 0.5) * 14.0;
            let vy = 2.5 + self.rand01() * 7.5;
            let vz = (self.rand01() - 0.5) * 14.0;
            let life = 0.25 + self.rand01() * 0.30;
            self.sparks.push(SparkParticle {
                pos,
                vel: Vec3::new(vx, vy, vz),
                life,
                max_life: 0.55,
                size: 0.14,
                color: [1.0, 0.72, 0.22],
            });
        }
    }

    pub fn step(&mut self, car: &VehicleState, dt: f32) {
        let fwd = (car.rot * Vec3::Z).normalize_or_zero();
        let right = (car.rot * (-Vec3::X)).normalize_or_zero();
        let speed_ratio = (car.speed_ms / 85.0).clamp(0.0, 1.0);

        // 1. Update additive HDR sparks
        let mut i = 0;
        while i < self.sparks.len() {
            let p = &mut self.sparks[i];
            p.life -= dt;
            if p.life <= 0.0 {
                self.sparks.swap_remove(i);
                continue;
            }
            p.vel.y -= 18.0 * dt;
            p.vel *= (1.0 - dt * 0.9).max(0.0);
            if p.pos.y < car.pos.y + 0.05 && p.vel.y < 0.0 {
                p.vel.y = -p.vel.y * 0.35;
            }
            p.pos += p.vel * dt;
            i += 1;
        }

        // 2. Update volumetric alpha-blended tire smoke & rooster spray puffs
        let mut s_i = 0;
        while s_i < self.smoke.len() {
            let p = &mut self.smoke[s_i];
            p.life -= dt;
            if p.life <= 0.0 {
                self.smoke.swap_remove(s_i);
                continue;
            }
            p.vel *= (1.0 - dt * 2.1).max(0.0);
            p.vel.y += 1.35 * dt; // Warm tire smoke rises & curls organically
            p.size += p.grow_rate * dt;
            p.pos += p.vel * dt;
            s_i += 1;
        }

        // 3. Emit Pacejka Slip-Driven Persistent Tire Skidmarks & Volumetric Drift Smoke per wheel!
        let wheels = *car.wheels();
        for (wi, w) in wheels.iter().enumerate() {
            let is_rear = wi >= 2;
            let lat_slip = (w.slip_angle.abs() - 0.13).max(0.0) * 2.6;
            let long_slip = (w.slip_ratio.abs() - 0.24).max(0.0) * 2.1;
            let drift_floor = if car.is_drifting && is_rear { 0.58 } else { 0.0 };
            let brake_floor = if car.is_braking && car.speed_ms > 20.0 { 0.42 } else { 0.0 };
            let load_scale = (w.normal_load_n / 3400.0).clamp(0.25, 1.35);
            let raw_intensity = lat_slip.max(long_slip).max(drift_floor).max(brake_floor) * load_scale;
            let on_puddle = w.surface == SurfaceMaterial::StandingPuddle;
            let should_mark = w.grounded
                && car.speed_ms > 7.5
                && (raw_intensity > 0.12 || (on_puddle && car.speed_ms > 22.0));

            if should_mark {
                let n = if w.contact_normal.length_squared() > 0.1 {
                    w.contact_normal.normalize()
                } else {
                    Vec3::Y
                };
                // Lift 2.8cm along surface normal + hardware GPU depth bias -> zero z-fighting!
                let center = w.contact_point + n * 0.028;
                let half_w = if is_rear { 0.215 } else { 0.180 };
                let (color, alpha) = if on_puddle {
                    // Hydroplane watery displacement streak
                    ([0.36, 0.48, 0.60], (0.28 + speed_ratio * 0.28).clamp(0.18, 0.55))
                } else {
                    // Deep charred vulcanized rubber streak
                    ([0.012, 0.014, 0.018], (raw_intensity * 0.72).clamp(0.16, 0.80))
                };

                if let Some(prev) = self.skid_anchors[wi] {
                    let delta = center - prev.center;
                    let dist = delta.length();
                    if dist > 3.8 {
                        // Break cleanly across resets/teleports
                        let side = right.reject_from(n).normalize_or_zero() * half_w;
                        self.skid_anchors[wi] = Some(SkidAnchor {
                            left: center - side,
                            right: center + side,
                            center,
                            color,
                            alpha,
                            v_dist: 0.0,
                        });
                    } else if dist >= 0.24 {
                        let travel_dir = delta / dist;
                        let side = travel_dir.cross(n).normalize_or_zero() * half_w;
                        let new_left = center - side;
                        let new_right = center + side;
                        let v_next = prev.v_dist + dist;

                        if self.skid_quads.len() >= MAX_SKID_QUADS {
                            self.skid_quads.pop_front();
                        }
                        self.skid_quads.push_back(SkidQuad {
                            a_left: prev.left,
                            a_right: prev.right,
                            b_left: new_left,
                            b_right: new_right,
                            color_a: prev.color,
                            color_b: color,
                            alpha_a: prev.alpha,
                            alpha_b: alpha,
                            v_a: prev.v_dist,
                            v_b: v_next,
                        });
                        self.skid_anchors[wi] = Some(SkidAnchor {
                            left: new_left,
                            right: new_right,
                            center,
                            color,
                            alpha,
                            v_dist: v_next,
                        });
                        self.skid_dirty = true;
                    }
                } else {
                    let side = right.reject_from(n).normalize_or_zero() * half_w;
                    self.skid_anchors[wi] = Some(SkidAnchor {
                        left: center - side,
                        right: center + side,
                        center,
                        color,
                        alpha,
                        v_dist: 0.0,
                    });
                }

                // Volumetric billowing drift smoke / puddle rooster-tail spray from exact contact patch!
                let emit_smoke = (is_rear && raw_intensity > 0.34 && car.speed_ms > 15.0)
                    || (on_puddle && car.speed_ms > 20.0);
                if emit_smoke && self.smoke.len() < MAX_SMOKE_PARTICLES {
                    let spawn_count = if on_puddle { 2 } else if car.is_drifting { 2 } else { 1 };
                    for _ in 0..spawn_count {
                        if self.smoke.len() >= MAX_SMOKE_PARTICLES {
                            break;
                        }
                        let jitter = Vec3::new(
                            (self.rand01() - 0.5) * 0.42,
                            0.14 + self.rand01() * 0.22,
                            (self.rand01() - 0.5) * 0.42,
                        );
                        let (smoke_col, base_alpha, init_size, grow, max_life) = if on_puddle {
                            // Misty sunlit-twilight water rooster plume
                            ([0.52, 0.66, 0.78], 0.34, 0.46, 1.55, 0.55 + self.rand01() * 0.25)
                        } else {
                            // Thick tire rubber smoke with warm subtle crimson tail-light tint!
                            let tail_tint = if car.is_braking { 0.14 } else { 0.06 };
                            let v = 0.62 + self.rand01() * 0.18;
                            (
                                [v + tail_tint, v * 0.96, v * 1.04],
                                (0.26 + raw_intensity * 0.22).clamp(0.22, 0.50),
                                0.52 + self.rand01() * 0.22,
                                2.15 + speed_ratio * 0.85,
                                0.75 + self.rand01() * 0.55,
                            )
                        };
                        let vel = -fwd * (3.2 + speed_ratio * 6.5)
                            + right * ((self.rand01() - 0.5) * 3.8 - car.slip_angle * 4.2)
                            + Vec3::Y * (1.1 + self.rand01() * 1.8);
                        self.smoke.push(SmokeParticle {
                            pos: w.contact_point + jitter,
                            vel,
                            life: max_life,
                            max_life,
                            size: init_size,
                            grow_rate: grow,
                            color: smoke_col,
                            base_alpha,
                        });
                    }
                }
            } else {
                // Wheel stopped slipping or lifted -> cleanly terminate current ribbon
                self.skid_anchors[wi] = None;
            }
        }

        // Subtle high-speed wet-tarmac mist behind rear wheels even when driving straight
        if car.speed_ms > 28.0 && self.smoke.len() < MAX_SMOKE_PARTICLES {
            let side = if self.rand01() > 0.5 { 1.0 } else { -1.0 };
            let spawn = car.pos - fwd * 1.85 + right * side + Vec3::Y * 0.22;
            let max_life = 0.36 + self.rand01() * 0.20;
            let vel = -fwd * (5.5 + speed_ratio * 8.0)
                + right * ((self.rand01() - 0.5) * 2.2)
                + Vec3::Y * (1.0 + self.rand01() * 1.3);
            self.smoke.push(SmokeParticle {
                pos: spawn,
                vel,
                life: max_life,
                max_life,
                size: 0.38 + speed_ratio * 0.28,
                grow_rate: 1.15,
                color: [0.42, 0.55, 0.68],
                base_alpha: 0.16,
            });
        }

        // 4. Emit fiery golden-orange HDR drift sparks & exact Rapier3D barrier contact sparks!
        if let Some(impact_pt) = car.last_impact_pos {
            let impact_n = car.last_impact_normal;
            for _ in 0..14 {
                if self.sparks.len() >= 280 {
                    break;
                }
                let jitter = Vec3::new(
                    (self.rand01() - 0.5) * 4.5,
                    1.8 + self.rand01() * 5.2,
                    (self.rand01() - 0.5) * 4.5,
                );
                let vel =
                    -fwd * (8.0 + car.speed_ms * 0.35) + impact_n * (5.5 + self.rand01() * 6.0) + jitter;
                let hot = self.rand01();
                let life = 0.28 + self.rand01() * 0.36;
                let size = 0.12 + self.rand01() * 0.11;
                self.sparks.push(SparkParticle {
                    pos: impact_pt + impact_n * 0.15,
                    vel,
                    life,
                    max_life: 0.64,
                    size,
                    color: [3.8, 1.55 + hot * 1.2, 0.25 + hot * 0.35],
                });
            }
        } else if (car.is_drifting || car.shake_impulse > 0.25) && car.speed_ms > 20.0 {
            let burst = if car.shake_impulse > 0.35 { 8 } else { 5 };
            for _ in 0..burst {
                if self.sparks.len() >= 280 {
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
                self.sparks.push(SparkParticle {
                    pos: spawn,
                    vel,
                    life,
                    max_life: 0.62,
                    size,
                    color: [3.2, 1.25 + hot * 1.1, 0.25 + hot * 0.3],
                });
            }
        }

        // 5. Record glowing crimson/cyan tail-light laser trail ribbon behind lightbar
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

    /// Rebuilds the persistent tire skidmark decal vertices only when new rubber was laid down.
    pub fn take_dirty_decals(&mut self) -> bool {
        if !self.skid_dirty {
            return false;
        }
        self.skid_dirty = false;
        self.decal_vertices.clear();
        let total = self.skid_quads.len();
        let fade_window = (MAX_SKID_QUADS / 6).max(1);
        for (idx, q) in self.skid_quads.iter().enumerate() {
            // Smoothly fade oldest 15% of ring buffer when full so marks never pop abruptly
            let age_fade = if total >= MAX_SKID_QUADS - fade_window && idx < fade_window {
                (idx as f32) / (fade_window as f32)
            } else {
                1.0
            };
            let ca = [q.color_a[0], q.color_a[1], q.color_a[2], q.alpha_a * age_fade];
            let cb = [q.color_b[0], q.color_b[1], q.color_b[2], q.alpha_b * age_fade];
            let v0 = ParticleVertex { position: q.a_left.to_array(), uv: [0.0, q.v_a], color: ca };
            let v1 = ParticleVertex { position: q.a_right.to_array(), uv: [1.0, q.v_a], color: ca };
            let v2 = ParticleVertex { position: q.b_right.to_array(), uv: [1.0, q.v_b], color: cb };
            let v3 = ParticleVertex { position: q.b_left.to_array(), uv: [0.0, q.v_b], color: cb };
            self.decal_vertices.extend_from_slice(&[v0, v1, v2, v0, v2, v3]);
        }
        true
    }

    /// Rebuilds the alpha-blended volumetric smoke buffer AND additive HDR particle buffer for this frame.
    pub fn build_vertices(&mut self, cam_eye: Vec3, cam_target: Vec3, elapsed_sec: f32, speed_ms: f32) {
        self.smoke_vertices.clear();
        self.vertices.clear();

        let cam_fwd = (cam_target - cam_eye).normalize_or_zero();
        let cam_right = cam_fwd.cross(Vec3::Y).normalize_or_zero();
        let cam_up = cam_right.cross(cam_fwd).normalize_or_zero();

        // A. Volumetric Alpha-Blended Drift Tire Smoke & Rain Rooster Spray
        for p in &self.smoke {
            let life_t = (p.life / p.max_life).clamp(0.0, 1.0);
            // Smooth quick fade-in (0.85..1.0) and lingering wispy fade-out (0.0..0.85)
            let fade_in = ((1.0 - life_t) * 6.5).clamp(0.0, 1.0);
            let alpha = fade_in * life_t * life_t * p.base_alpha;
            let half = p.size * 0.5;
            let rx = cam_right * half;
            let ry = cam_up * half;
            let c = [p.color[0], p.color[1], p.color[2], alpha];
            push_quad(
                &mut self.smoke_vertices,
                p.pos - rx - ry,
                p.pos + rx - ry,
                p.pos + rx + ry,
                p.pos - rx + ry,
                c,
                c,
            );
        }

        // B. Glowing Twin Tail-Light Ribbons (Additive HDR)
        if self.trail.len() >= 2 {
            let n = self.trail.len();
            for i in 0..(n - 1) {
                let a = self.trail[i];
                let b = self.trail[i + 1];
                let fade_a = (i as f32 / n as f32).powi(2) * a.intensity;
                let fade_b = ((i + 1) as f32 / n as f32).powi(2) * b.intensity;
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

        // C. Velocity-Stretched Fiery HDR Drift & Barrier Sparks (Additive)
        for p in &self.sparks {
            let t = (p.life / p.max_life).clamp(0.0, 1.0);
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

        // D. Subtle Golden-Hour Atmospheric Sun-Motes / High-Speed Airflow Shimmer (zero harsh rain streaks!)
        let speed_factor = (speed_ms / 85.0).clamp(0.0, 1.0);
        let mote_count = if speed_ms > 22.0 { 42 } else { 20 };
        let flow_dir = (-cam_fwd * (0.65 + speed_factor * 0.35) + Vec3::new(0.08, -0.06, 0.0)).normalize();
        let mote_side = flow_dir.cross(cam_up).normalize_or_zero() * 0.018;
        let mote_len = 0.12 + speed_factor * 0.75;

        for i in 0..mote_count {
            let fi = i as f32;
            let rx = ((fi * 17.31).sin() * 43758.545).fract().abs() * 26.0 - 13.0;
            let rz = ((fi * 29.73).cos() * 29183.123).fract().abs() * 22.0 + 3.5;
            let drift_phase = (((fi * 11.17).sin() * 12345.67).fract().abs() + elapsed_sec * (0.18 + speed_factor * 1.1)) % 1.0;
            let ry = 4.2 - drift_phase * 5.2;

            let mote_pos = cam_eye + cam_fwd * rz + cam_right * rx + Vec3::Y * ry;
            let top = mote_pos - flow_dir * (mote_len * 0.5);
            let bot = mote_pos + flow_dir * (mote_len * 0.5);
            let col = [1.0, 0.88, 0.62, 0.08 + speed_factor * 0.07];
            push_quad(
                &mut self.vertices,
                top - mote_side,
                top + mote_side,
                bot + mote_side,
                bot - mote_side,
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
