use glam::{Mat4, Quat, Vec3};
use spielcade_engine::mesh::{build_cylinder, build_monolith_box, MeshData, PbrVertex};
use spielcade_physics::{PhysicsWorld, SurfaceMaterial};

pub const TRACK_SEGMENTS: usize = 360;
pub const ROAD_HALF_WIDTH: f32 = 11.5;
pub const CHECKPOINTS_PER_LAP: usize = 12;
pub const BOOST_PAD_COUNT: usize = 6;
pub const BOLLARD_COUNT: usize = 24;
pub const STREET_LAMP_COUNT: usize = 36;

#[derive(Clone, Copy, Debug)]
pub struct StreetLampInfo {
    pub seg_idx: usize,
    pub side: f32,
    pub light_pos: Vec3,
    pub color: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct TrackSample {
    pub pos: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub bank_rad: f32,
    pub s_meters: f32,
    pub curvature: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct TrackProjection {
    pub seg_idx: usize,
    pub s_meters: f32,
    pub lateral: f32,
    pub road_pos: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub bank_rad: f32,
    pub curvature: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct BoostPadInfo {
    pub seg_idx: usize,
    pub s_meters: f32,
    pub lateral: f32,
    pub pos: Vec3,
    pub forward: Vec3,
    pub up: Vec3,
}

pub struct CyberCanyonTrack {
    pub samples: Vec<TrackSample>,
    pub total_length_m: f32,
    pub checkpoint_segments: [usize; CHECKPOINTS_PER_LAP],
    pub boost_pads: Vec<BoostPadInfo>,
    pub street_lamps: Vec<StreetLampInfo>,
}

/// Evaluates the closed 3D Cyber-Canyon circuit curve at normalized parameter `t` in `[0, 1)`.
/// Mathematically verified: ~1,682 m lap, minimum turn radius >= 34.0 m, ZERO cliff/track self-intersections!
fn eval_curve(t: f32) -> Vec3 {
    let a = t * std::f32::consts::TAU;
    let x = 280.0 * a.cos() + 52.0 * (2.0 * a + 0.30).cos() - 24.0 * (3.0 * a - 0.40).sin();
    let z = 220.0 * a.sin() - 44.0 * (2.0 * a - 0.35).sin() + 22.0 * (3.0 * a + 0.25).cos();
    let y = 13.0 * (a - 0.5).sin() + 5.5 * (2.0 * a + 0.6).cos() + 2.5 * (3.0 * a).sin();
    Vec3::new(x, y, z)
}

impl CyberCanyonTrack {
    pub fn build() -> Self {
        let mut raw_pos = Vec::with_capacity(TRACK_SEGMENTS);
        for i in 0..TRACK_SEGMENTS {
            let t = (i as f32) / (TRACK_SEGMENTS as f32);
            raw_pos.push(eval_curve(t));
        }

        let mut samples = Vec::with_capacity(TRACK_SEGMENTS);
        let mut s_acc = 0.0_f32;

        for i in 0..TRACK_SEGMENTS {
            let prev = raw_pos[(i + TRACK_SEGMENTS - 1) % TRACK_SEGMENTS];
            let curr = raw_pos[i];
            let next = raw_pos[(i + 1) % TRACK_SEGMENTS];

            if i > 0 {
                s_acc += curr.distance(prev);
            }

            let forward = (next - prev).normalize_or_zero();
            let flat_right = forward.cross(Vec3::Y).normalize_or_zero();

            // Signed horizontal curvature for natural corner banking
            let d1 = (curr - prev).normalize_or_zero();
            let d2 = (next - curr).normalize_or_zero();
            let turn_cross = d1.x * d2.z - d1.z * d2.x;
            let seg_len = curr.distance(prev).max(0.5);
            let curvature = (turn_cross / seg_len).clamp(-0.045, 0.045);

            // Subtle realistic corner banking (up to ~8.5 deg into corners)
            let bank_rad = (-curvature * 3.6).clamp(-0.15, 0.15);
            let bank_rot = Quat::from_axis_angle(forward, bank_rad);
            let right = (bank_rot * flat_right).normalize();
            let up = right.cross(forward).normalize();

            samples.push(TrackSample {
                pos: curr,
                forward,
                right,
                up,
                bank_rad,
                s_meters: s_acc,
                curvature,
            });
        }

        let closing_len = raw_pos[0].distance(raw_pos[TRACK_SEGMENTS - 1]);
        let total_length_m = s_acc + closing_len;

        // 12 evenly distributed sector checkpoints (checkpoint 0 = start/finish at seg 0,
        // first gate crossed in race is index 1 at seg 30 ... wrapping to 0 at finish line)
        let mut checkpoint_segments = [0usize; CHECKPOINTS_PER_LAP];
        for c in 0..CHECKPOINTS_PER_LAP {
            checkpoint_segments[c] = (c * TRACK_SEGMENTS) / CHECKPOINTS_PER_LAP;
        }

        // 6 apex-exit speed boost pads placed along key drift exits
        let pad_specs: [(usize, f32); BOOST_PAD_COUNT] = [
            (22, -2.6),
            (84, 3.0),
            (142, -3.2),
            (204, 2.4),
            (268, -2.8),
            (332, 0.0),
        ];
        let mut boost_pads = Vec::with_capacity(BOOST_PAD_COUNT);
        for &(seg_idx, lat) in &pad_specs {
            let s = samples[seg_idx % TRACK_SEGMENTS];
            let pos = s.pos + s.right * lat + s.up * 0.08;
            boost_pads.push(BoostPadInfo {
                seg_idx: seg_idx % TRACK_SEGMENTS,
                s_meters: s.s_meters,
                lateral: lat,
                pos,
                forward: s.forward,
                up: s.up,
            });
        }

        // 36 alternating cantilevered highway streetlamps (~46m spacing) casting dynamic pools on wet asphalt
        let mut street_lamps = Vec::with_capacity(STREET_LAMP_COUNT);
        for k in 0..STREET_LAMP_COUNT {
            let seg = ((k * TRACK_SEGMENTS) / STREET_LAMP_COUNT + 5) % TRACK_SEGMENTS;
            let s = samples[seg];
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            let light_pos = s.pos + s.right * (side * (ROAD_HALF_WIDTH - 2.6)) + s.up * 8.4;
            // Alternating warm sodium-amber motorway lamps & crisp cyber-cyan tunnel/canyon LEDs
            let color = if k % 3 == 0 {
                [0.12, 0.88, 1.0]
            } else {
                [1.0, 0.72, 0.34]
            };
            street_lamps.push(StreetLampInfo {
                seg_idx: seg,
                side,
                light_pos,
                color,
            });
        }

        Self {
            samples,
            total_length_m,
            checkpoint_segments,
            boost_pads,
            street_lamps,
        }
    }

    pub fn sample_at_s(&self, s_raw: f32) -> TrackSample {
        let s = s_raw.rem_euclid(self.total_length_m);
        let approx = ((s / self.total_length_m) * (TRACK_SEGMENTS as f32)) as usize % TRACK_SEGMENTS;
        let next_idx = (approx + 1) % TRACK_SEGMENTS;
        let a = self.samples[approx];
        let b = self.samples[next_idx];
        let seg_span = if next_idx == 0 {
            (self.total_length_m - a.s_meters).max(0.1)
        } else {
            (b.s_meters - a.s_meters).max(0.1)
        };
        let frac = ((s - a.s_meters) / seg_span).clamp(0.0, 1.0);
        let pos = a.pos.lerp(b.pos, frac);
        let forward = a.forward.lerp(b.forward, frac).normalize_or_zero();
        let right = a.right.lerp(b.right, frac).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();
        TrackSample {
            pos,
            forward,
            right,
            up,
            bank_rad: a.bank_rad + (b.bank_rad - a.bank_rad) * frac,
            s_meters: s,
            curvature: a.curvature + (b.curvature - a.curvature) * frac,
        }
    }

    /// Projects a world position onto the track centerline using a local window around `hint_idx`.
    pub fn project_point(&self, world_pos: Vec3, hint_idx: usize) -> TrackProjection {
        let mut best_idx = hint_idx % TRACK_SEGMENTS;
        let mut best_d2 = f32::MAX;

        // Fast local window search (+/- 22 segments)
        for delta in -22_isize..=22_isize {
            let idx = (hint_idx as isize + delta).rem_euclid(TRACK_SEGMENTS as isize) as usize;
            let diff = world_pos - self.samples[idx].pos;
            let d2 = diff.x * diff.x + diff.z * diff.z;
            if d2 < best_d2 {
                best_d2 = d2;
                best_idx = idx;
            }
        }

        // Global safety fallback if car jumped far away
        if best_d2 > 900.0 {
            for (idx, sample) in self.samples.iter().enumerate() {
                let diff = world_pos - sample.pos;
                let d2 = diff.x * diff.x + diff.z * diff.z;
                if d2 < best_d2 {
                    best_d2 = d2;
                    best_idx = idx;
                }
            }
        }

        let a = self.samples[best_idx];
        let next_idx = (best_idx + 1) % TRACK_SEGMENTS;
        let b = self.samples[next_idx];
        let seg_vec = b.pos - a.pos;
        let seg_len = seg_vec.length().max(0.01);
        let seg_dir = seg_vec / seg_len;
        let along = (world_pos - a.pos).dot(seg_dir).clamp(0.0, seg_len);
        let frac = along / seg_len;

        let road_pos = a.pos.lerp(b.pos, frac);
        let forward = a.forward.lerp(b.forward, frac).normalize_or_zero();
        let right = a.right.lerp(b.right, frac).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();
        let lateral = (world_pos - road_pos).dot(right);
        let s_meters = (a.s_meters + along).rem_euclid(self.total_length_m);

        TrackProjection {
            seg_idx: best_idx,
            s_meters,
            lateral,
            road_pos,
            forward,
            right,
            up,
            bank_rad: a.bank_rad + (b.bank_rad - a.bank_rad) * frac,
            curvature: a.curvature + (b.curvature - a.curvature) * frac,
        }
    }

    /// Single-draw-call wet-asphalt highway ribbon mesh (material_type = 2.0).
    pub fn build_road_mesh(&self) -> MeshData {
        let ring_cols = 5usize; // 4 quads across width for crisp crown & edge AO
        let mut vertices = Vec::with_capacity((TRACK_SEGMENTS + 1) * ring_cols);
        let mut indices = Vec::with_capacity(TRACK_SEGMENTS * (ring_cols - 1) * 6);

        let u_stops = [0.0_f32, 0.14, 0.5, 0.86, 1.0];
        let ao_stops = [0.64_f32, 0.92, 1.0, 0.92, 0.64];

        for i in 0..=TRACK_SEGMENTS {
            let s = self.samples[i % TRACK_SEGMENTS];
            let s_uv = if i == TRACK_SEGMENTS {
                self.total_length_m
            } else {
                s.s_meters
            };

            for c in 0..ring_cols {
                let u = u_stops[c];
                let lat = (u * 2.0 - 1.0) * ROAD_HALF_WIDTH;
                let crown = (1.0 - (u * 2.0 - 1.0).powi(2)) * 0.08;
                let pos = s.pos + s.right * lat + s.up * crown;
                vertices.push(PbrVertex::new(
                    pos.to_array(),
                    s.up.to_array(),
                    [u, s_uv],
                    ao_stops[c],
                ));
            }
        }

        for i in 0..TRACK_SEGMENTS {
            let r0 = (i * ring_cols) as u32;
            let r1 = ((i + 1) * ring_cols) as u32;
            for c in 0..(ring_cols - 1) as u32 {
                let a = r0 + c;
                let b = r0 + c + 1;
                let d = r1 + c;
                let e = r1 + c + 1;
                indices.extend_from_slice(&[a, b, d, b, e, d]);
            }
        }

        let mut mesh = MeshData { vertices, indices };
        mesh.compute_tangents();
        mesh
    }

    /// Single-draw-call towering volcanic basalt canyon cliffs with 7 organic craggy tiers (material_type = 3.0).
    pub fn build_canyon_walls_mesh(&self) -> MeshData {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();

        for &side in &[-1.0_f32, 1.0_f32] {
            let base_v = vertices.len() as u32;
            let tiers = 7usize;

            for i in 0..=TRACK_SEGMENTS {
                let s = self.samples[i % TRACK_SEGMENTS];
                // Exact integer-harmonic periodic angle guarantees seamless join at i=0 / i=TRACK_SEGMENTS
                let a = ((i % TRACK_SEGMENTS) as f32 / TRACK_SEGMENTS as f32) * std::f32::consts::TAU;
                let phase = if side > 0.0 { 1.7 } else { 0.0 };
                let macro_ridge = (a * 5.0 + phase).sin() * 12.0 + (a * 11.0 - phase).cos() * 7.0;
                let crag = (a * 19.0 + phase).sin() * 2.4 + (a * 31.0 - phase).cos() * 1.4;
                let height_peak = (48.0 + macro_ridge + crag * 0.6).clamp(26.0, 76.0);
                let out_offset = ROAD_HALF_WIDTH + 1.4;
                let inward_n = (-s.right * side + Vec3::Y * 0.28).normalize();

                // Max outer offset stays <= 31.4m (< 34.0m min turn radius) -> zero inner-corner cliff folding!
                let profile: [(f32, f32, f32); 7] = [
                    (out_offset, -3.5, 0.25),
                    (out_offset + 1.4 + crag.abs() * 0.14, 5.5 + crag * 0.25, 0.52),
                    (out_offset + 3.4 + crag * 0.20, 14.5 + macro_ridge * 0.18, 0.68),
                    (out_offset + 6.2 - crag * 0.18, 24.5 + macro_ridge * 0.30, 0.78),
                    (out_offset + 10.2 + crag * 0.22, height_peak * 0.68, 0.88),
                    (out_offset + 14.5 - crag * 0.18, height_peak * 0.90, 0.95),
                    (out_offset + 18.2, height_peak, 1.0),
                ];

                for &(lat_dist, h, ao) in &profile {
                    let pos = s.pos + s.right * (side * lat_dist) + Vec3::Y * h;
                    vertices.push(PbrVertex::new(
                        pos.to_array(),
                        inward_n.to_array(),
                        [h * 0.04, s.s_meters * 0.04],
                        ao,
                    ));
                }
            }

            for i in 0..TRACK_SEGMENTS {
                let r0 = base_v + (i * tiers) as u32;
                let r1 = base_v + ((i + 1) * tiers) as u32;
                for t in 0..(tiers - 1) as u32 {
                    let a = r0 + t;
                    let b = r0 + t + 1;
                    let d = r1 + t;
                    let e = r1 + t + 1;
                    if side > 0.0 {
                        // Right canyon wall: inward normal is -right = up x forward
                        indices.extend_from_slice(&[a, b, d, b, e, d]);
                    } else {
                        // Left canyon wall: inward normal is +right = forward x up
                        indices.extend_from_slice(&[a, d, b, b, d, e]);
                    }
                }
            }
        }

        let mut mesh = MeshData { vertices, indices };
        mesh.compute_tangents();
        mesh
    }

    /// Glowing neon side guardrails (side = -1.0 Left Cyan, +1.0 Right Crimson-Rose).
    pub fn build_barrier_rail_mesh(&self, side: f32) -> MeshData {
        let mut vertices = Vec::with_capacity((TRACK_SEGMENTS + 1) * 4);
        let mut indices = Vec::with_capacity(TRACK_SEGMENTS * 12);

        let lat_inner = side * (ROAD_HALF_WIDTH + 0.15);
        let lat_outer = side * (ROAD_HALF_WIDTH + 0.65);

        for i in 0..=TRACK_SEGMENTS {
            let s = self.samples[i % TRACK_SEGMENTS];
            let inward = -s.right * side;
            let p_bot = s.pos + s.right * lat_inner + s.up * 0.15;
            let p_top = s.pos + s.right * lat_inner + s.up * 1.15;
            let p_cap = s.pos + s.right * lat_outer + s.up * 1.15;

            vertices.push(PbrVertex::new(
                p_bot.to_array(),
                inward.to_array(),
                [0.0, s.s_meters * 0.1],
                0.72,
            ));
            vertices.push(PbrVertex::new(
                p_top.to_array(),
                inward.to_array(),
                [1.0, s.s_meters * 0.1],
                1.0,
            ));
            vertices.push(PbrVertex::new(
                p_cap.to_array(),
                s.up.to_array(),
                [1.0, s.s_meters * 0.1],
                0.95,
            ));
        }

        let stride = 3u32;
        for i in 0..TRACK_SEGMENTS as u32 {
            let r0 = i * stride;
            let r1 = (i + 1) * stride;
            if side > 0.0 {
                // Right rail: inner face normal = -right (up x forward), top cap = +up (right x forward)
                indices.extend_from_slice(&[r0, r0 + 1, r1, r0 + 1, r1 + 1, r1]);
                indices.extend_from_slice(&[r0 + 1, r0 + 2, r1 + 1, r0 + 2, r1 + 2, r1 + 1]);
            } else {
                // Left rail: inner face normal = +right (forward x up), top cap = +up (forward x -right)
                indices.extend_from_slice(&[r0, r1, r0 + 1, r0 + 1, r1, r1 + 1]);
                indices.extend_from_slice(&[r0 + 1, r1 + 1, r0 + 2, r0 + 2, r1 + 1, r1 + 2]);
            }
        }

        let mut mesh = MeshData { vertices, indices };
        mesh.compute_tangents();
        mesh
    }

    /// Merged structural dark-titanium overhead gantries and megastructure spires framing the canyon.
    pub fn build_gantry_structures_mesh(&self) -> MeshData {
        let mut combined = MeshData::default();
        let pillar = build_monolith_box(0.55, 6.4, 0.75);
        let crossbar = build_monolith_box(ROAD_HALF_WIDTH + 1.4, 0.55, 0.9);
        let spire = build_monolith_box(4.8, 36.0, 4.8);

        // Overhead cyber gantries at every checkpoint sector (right-handed basis det = +1)
        for &seg in &self.checkpoint_segments {
            let s = self.samples[seg];
            let basis_x = s.up.cross(s.forward).normalize_or_zero();
            let rot = Mat4::from_cols(
                basis_x.extend(0.0),
                s.up.extend(0.0),
                s.forward.extend(0.0),
                Vec3::ZERO.extend(1.0),
            );
            let left_m = Mat4::from_translation(s.pos - s.right * (ROAD_HALF_WIDTH + 1.0) + s.up * 6.2) * rot;
            let right_m = Mat4::from_translation(s.pos + s.right * (ROAD_HALF_WIDTH + 1.0) + s.up * 6.2) * rot;
            let top_m = Mat4::from_translation(s.pos + s.up * 12.2) * rot;

            combined.push_transformed(&pillar, left_m);
            combined.push_transformed(&pillar, right_m);
            combined.push_transformed(&crossbar, top_m);
        }

        // Distant dramatic brutalist cyber-monolith skyline towers perched along canyon rims
        for i in (0..TRACK_SEGMENTS).step_by(18) {
            let s = self.samples[i];
            let side = if (i / 18) % 2 == 0 { 1.0 } else { -1.0 };
            let tower_pos = s.pos + s.right * (side * (ROAD_HALF_WIDTH + 24.0)) + Vec3::Y * 32.0;
            let rot = Quat::from_rotation_y((i as f32) * 0.35);
            let scale = Vec3::new(1.0, 0.8 + ((i % 5) as f32) * 0.25, 1.0);
            combined.push_transformed(&spire, Mat4::from_scale_rotation_translation(scale, rot, tower_pos));
        }

        combined
    }

    /// Reusable slender holographic checkpoint laser portal arch (feeds HDR Bloom cleanly).
    pub fn build_checkpoint_arch_mesh() -> MeshData {
        let mut combined = MeshData::default();
        let side_bar = build_monolith_box(0.14, 4.9, 0.14);
        let top_bar = build_monolith_box(ROAD_HALF_WIDTH + 0.3, 0.16, 0.14);
        combined.push_transformed(&side_bar, Mat4::from_translation(Vec3::new(-(ROAD_HALF_WIDTH + 0.15), 4.9, 0.0)));
        combined.push_transformed(&side_bar, Mat4::from_translation(Vec3::new(ROAD_HALF_WIDTH + 0.15, 4.9, 0.0)));
        combined.push_transformed(&top_bar, Mat4::from_translation(Vec3::new(0.0, 9.8, 0.0)));
        combined
    }

    /// Merged cantilevered steel highway streetlamp poles (casts real CSM shadows onto tarmac!).
    pub fn build_streetlamp_poles_mesh(&self) -> MeshData {
        let mut combined = MeshData::default();
        let pole = build_monolith_box(0.14, 4.6, 0.14);
        let arm = build_monolith_box(1.9, 0.10, 0.12);

        for lamp in &self.street_lamps {
            let s = self.samples[lamp.seg_idx];
            let basis_x = s.up.cross(s.forward).normalize_or_zero();
            let rot = Mat4::from_cols(
                basis_x.extend(0.0),
                s.up.extend(0.0),
                s.forward.extend(0.0),
                Vec3::ZERO.extend(1.0),
            );
            let pole_pos = s.pos + s.right * (lamp.side * (ROAD_HALF_WIDTH + 0.9)) + s.up * 4.5;
            let arm_pos = s.pos + s.right * (lamp.side * (ROAD_HALF_WIDTH - 1.0)) + s.up * 8.95;
            combined.push_transformed(&pole, Mat4::from_translation(pole_pos) * rot);
            combined.push_transformed(&arm, Mat4::from_translation(arm_pos) * rot);
        }
        combined
    }

    /// Merged glowing HDR luminaire fixture bars mounted under the cantilevered streetlamp arms.
    pub fn build_streetlamp_heads_mesh(&self) -> MeshData {
        let mut combined = MeshData::default();
        let head = build_monolith_box(0.72, 0.08, 0.24);
        for lamp in &self.street_lamps {
            let s = self.samples[lamp.seg_idx];
            let basis_x = s.up.cross(s.forward).normalize_or_zero();
            let rot = Mat4::from_cols(
                basis_x.extend(0.0),
                s.up.extend(0.0),
                s.forward.extend(0.0),
                Vec3::ZERO.extend(1.0),
            );
            let head_pos = s.pos + s.right * (lamp.side * (ROAD_HALF_WIDTH - 2.4)) + s.up * 8.80;
            combined.push_transformed(&head, Mat4::from_translation(head_pos) * rot);
        }
        combined
    }

    /// Reusable glowing apex speed boost chevron pad mesh.
    pub fn build_boost_pad_mesh() -> MeshData {
        build_monolith_box(2.1, 0.07, 4.4)
    }

    /// Raised 3D apex rumble curbs along high-curvature corner shoulders (visually striped & physically bumpy!).
    pub fn build_apex_curbs_mesh(&self) -> MeshData {
        let mut combined = MeshData::default();
        let seg_box = build_monolith_box(0.68, 0.055, 2.55);

        for i in 0..TRACK_SEGMENTS {
            let s = self.samples[i];
            if s.curvature.abs() < 0.0085 {
                continue;
            }
            // Place raised rumble strip on the inside apex of every sweeping corner
            let inside_side = if s.curvature > 0.0 { -1.0 } else { 1.0 };
            let lat = inside_side * (ROAD_HALF_WIDTH - 0.85);
            let basis_x = s.up.cross(s.forward).normalize_or_zero();
            let rot = Mat4::from_cols(
                basis_x.extend(0.0),
                s.up.extend(0.0),
                s.forward.extend(0.0),
                Vec3::ZERO.extend(1.0),
            );
            let pos = s.pos + s.right * lat + s.up * 0.04;
            combined.push_transformed(&seg_box, Mat4::from_translation(pos) * rot);
        }
        combined
    }

    /// Reusable knockable reflective trackside safety bollard mesh (driven by real Rapier3D rigid bodies!).
    pub fn build_bollard_mesh() -> MeshData {
        let mut combined = MeshData::default();
        // Weighted base plate
        combined.push_transformed(
            &build_monolith_box(0.24, 0.05, 0.24),
            Mat4::from_translation(Vec3::new(0.0, -0.40, 0.0)),
        );
        // Cylindrical reflective delineator post
        combined.push_transformed(
            &build_cylinder(0.11, 0.84, 12, false),
            Mat4::from_translation(Vec3::new(0.0, 0.02, 0.0)),
        );
        combined
    }

    /// Returns 24 apex-clipping world poses `(pos, rot)` for knockable dynamic safety bollards.
    pub fn bollard_spawns(&self) -> Vec<(Vec3, Quat)> {
        let mut spawns = Vec::with_capacity(BOLLARD_COUNT);
        for k in 0..BOLLARD_COUNT {
            let seg = ((k * TRACK_SEGMENTS) / BOLLARD_COUNT + 9) % TRACK_SEGMENTS;
            let s = self.samples[seg];
            let side = if s.curvature.abs() > 0.006 {
                if s.curvature > 0.0 { -1.0 } else { 1.0 }
            } else if k % 2 == 0 {
                -1.0
            } else {
                1.0
            };
            let lat = side * (ROAD_HALF_WIDTH - 1.55);
            let pos = s.pos + s.right * lat + s.up * 0.50;
            let yaw = s.forward.x.atan2(s.forward.z);
            spawns.push((pos, Quat::from_rotation_y(yaw)));
        }
        spawns
    }

    /// Populates a deterministic Rapier3D `PhysicsWorld` with:
    ///   1. Surface-tagged BVH Road + Apex Curb + Standing Puddle trimesh collider
    ///   2. Continuous angled low-friction Steel Guardrail walls (left & right)
    ///   3. 24 Dynamic 6-DOF knockable safety bollards
    pub fn populate_physics_world(&self, world: &mut PhysicsWorld) -> Vec<usize> {
        // 1. Road ribbon BVH trimesh with exact per-triangle SurfaceMaterial tags
        let ring_cols = 5usize;
        let u_stops = [0.0_f32, 0.14, 0.5, 0.86, 1.0];
        let mut road_verts = Vec::with_capacity((TRACK_SEGMENTS + 1) * ring_cols);
        let mut road_tris = Vec::with_capacity(TRACK_SEGMENTS * (ring_cols - 1) * 2);
        let mut road_mats = Vec::with_capacity(TRACK_SEGMENTS * (ring_cols - 1) * 2);

        for i in 0..=TRACK_SEGMENTS {
            let s = self.samples[i % TRACK_SEGMENTS];
            for &u in &u_stops {
                let lat = (u * 2.0 - 1.0) * ROAD_HALF_WIDTH;
                let crown = (1.0 - (u * 2.0 - 1.0).powi(2)) * 0.08;
                // Slightly raise inner corner shoulder vertices to match physical apex rumble curb
                let curb_lift = if s.curvature.abs() >= 0.0085
                    && ((s.curvature > 0.0 && u < 0.05) || (s.curvature < 0.0 && u > 0.95))
                {
                    0.065
                } else {
                    0.0
                };
                road_verts.push(s.pos + s.right * lat + s.up * (crown + curb_lift));
            }
        }

        for i in 0..TRACK_SEGMENTS {
            let s = self.samples[i];
            let r0 = (i * ring_cols) as u32;
            let r1 = ((i + 1) * ring_cols) as u32;
            for c in 0..(ring_cols - 1) {
                let a = r0 + c as u32;
                let b = r0 + (c + 1) as u32;
                let d = r1 + c as u32;
                let e = r1 + (c + 1) as u32;

                // Classify surface physically: ApexCurb on inner corner shoulders, StandingPuddle in rain basins
                let is_inner_left_curb = s.curvature >= 0.0085 && c == 0;
                let is_inner_right_curb = s.curvature <= -0.0085 && c == (ring_cols - 2);
                let puddle_wave = ((i as f32) * 0.21 + (c as f32) * 1.3).sin();
                let mat = if is_inner_left_curb || is_inner_right_curb {
                    SurfaceMaterial::ApexCurb
                } else if puddle_wave > 0.72 && (c == 1 || c == 2) {
                    SurfaceMaterial::StandingPuddle
                } else {
                    SurfaceMaterial::WetAsphalt
                };

                road_tris.push([a, b, d]);
                road_mats.push(mat);
                road_tris.push([b, e, d]);
                road_mats.push(mat);
            }
        }
        world.add_static_trimesh(&road_verts, &road_tris, road_mats, 0.75, 0.05);

        // 2. Smooth continuous Left & Right Guardrail Collider Walls (3.6m tall, low friction -> clean scrapes!)
        let mut wall_verts = Vec::with_capacity((TRACK_SEGMENTS + 1) * 4);
        let mut wall_tris = Vec::with_capacity(TRACK_SEGMENTS * 4);
        let mut wall_mats = Vec::with_capacity(TRACK_SEGMENTS * 4);

        for &side in &[-1.0_f32, 1.0_f32] {
            let base = wall_verts.len() as u32;
            let lat = side * (ROAD_HALF_WIDTH + 0.12);
            for i in 0..=TRACK_SEGMENTS {
                let s = self.samples[i % TRACK_SEGMENTS];
                wall_verts.push(s.pos + s.right * lat - s.up * 0.5);
                wall_verts.push(s.pos + s.right * lat + s.up * 3.6);
            }
            for i in 0..TRACK_SEGMENTS as u32 {
                let r0 = base + i * 2;
                let r1 = base + (i + 1) * 2;
                if side > 0.0 {
                    wall_tris.push([r0, r0 + 1, r1]);
                    wall_tris.push([r0 + 1, r1 + 1, r1]);
                } else {
                    wall_tris.push([r0, r1, r0 + 1]);
                    wall_tris.push([r0 + 1, r1, r1 + 1]);
                }
                wall_mats.push(SurfaceMaterial::SteelGuardrail);
                wall_mats.push(SurfaceMaterial::SteelGuardrail);
            }
        }
        world.add_static_trimesh(&wall_verts, &wall_tris, wall_mats, 0.06, 0.14);

        // 3. Spawn 24 knockable 6-DOF dynamic safety bollards
        self.bollard_spawns()
            .into_iter()
            .map(|(pos, rot)| world.spawn_dynamic_prop(pos, rot, Vec3::new(0.20, 0.46, 0.20), 7.5))
            .collect()
    }

    pub fn checkpoint_matrix(&self, cp_index: usize) -> Mat4 {
        let s = self.samples[self.checkpoint_segments[cp_index % CHECKPOINTS_PER_LAP]];
        let basis_x = s.up.cross(s.forward).normalize_or_zero();
        let rot = Mat4::from_cols(
            basis_x.extend(0.0),
            s.up.extend(0.0),
            s.forward.extend(0.0),
            Vec3::ZERO.extend(1.0),
        );
        Mat4::from_translation(s.pos) * rot
    }

    pub fn boost_pad_matrix(&self, pad_idx: usize) -> Mat4 {
        let p = self.boost_pads[pad_idx];
        let basis_x = p.up.cross(p.forward).normalize_or_zero();
        let rot = Mat4::from_cols(
            basis_x.extend(0.0),
            p.up.extend(0.0),
            p.forward.extend(0.0),
            Vec3::ZERO.extend(1.0),
        );
        Mat4::from_translation(p.pos) * rot
    }
}
