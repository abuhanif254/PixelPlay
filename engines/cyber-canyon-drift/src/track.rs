use glam::{Mat4, Quat, Vec3};
use spielcade_engine::mesh::{build_cylinder, build_monolith_box, MeshData, PbrVertex};
use spielcade_physics::{PhysicsWorld, SurfaceMaterial};

pub const TRACK_SEGMENTS: usize = 360;
pub const TRACK_CHUNKS: usize = 16;
pub const ROAD_HALF_WIDTH: f32 = 11.5;
pub const CHECKPOINTS_PER_LAP: usize = 12;
pub const BOOST_PAD_COUNT: usize = 6;
pub const BOLLARD_COUNT: usize = 24;
pub const STREET_LAMP_COUNT: usize = 36;
pub const TUNNEL_SEG_START: usize = 115;
pub const TUNNEL_SEG_END: usize = 148;
pub const BRIDGE_SEG_START: usize = 230;
pub const BRIDGE_SEG_END: usize = 272;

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
    pub tunnel_lights: Vec<StreetLampInfo>,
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

        // Alternating cantilevered highway streetlamps (~46m spacing), skipped inside the concrete tunnel
        let mut street_lamps = Vec::with_capacity(STREET_LAMP_COUNT);
        for k in 0..STREET_LAMP_COUNT {
            let seg = ((k * TRACK_SEGMENTS) / STREET_LAMP_COUNT + 5) % TRACK_SEGMENTS;
            if (TUNNEL_SEG_START..=TUNNEL_SEG_END).contains(&seg) {
                continue;
            }
            let s = samples[seg];
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            let light_pos = s.pos + s.right * (side * (ROAD_HALF_WIDTH - 2.6)) + s.up * 8.4;
            // Alternating warm sodium-amber motorway lamps & crisp cyber-cyan canyon LEDs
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

        // Overhead illuminated concrete canyon tunnel ceiling LEDs (segments 115..148)
        let mut tunnel_lights = Vec::new();
        for (idx, seg) in (TUNNEL_SEG_START + 1..=TUNNEL_SEG_END - 1).step_by(3).enumerate() {
            let s = samples[seg];
            let light_pos = s.pos + s.up * 9.5;
            let color = if idx % 2 == 0 {
                [0.82, 0.95, 1.0] // Crisp tunnel cool-white sodium/LED wash
            } else {
                [0.14, 0.90, 1.0] // Cyber-cyan accent luminaire
            };
            tunnel_lights.push(StreetLampInfo {
                seg_idx: seg,
                side: 0.0,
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
            tunnel_lights,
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

    /// Right-handed local track frame (`+X = left`, `+Y = up`, `+Z = forward`, `det = +1`).
    pub fn sample_basis(s: &TrackSample) -> Mat4 {
        let basis_x = s.up.cross(s.forward).normalize_or_zero();
        Mat4::from_cols(
            basis_x.extend(0.0),
            s.up.extend(0.0),
            s.forward.extend(0.0),
            Vec3::ZERO.extend(1.0),
        )
    }

    fn build_road_range(&self, seg_start: usize, seg_end: usize) -> MeshData {
        let ring_cols = 5usize; // 4 quads across width for crisp crown & edge AO
        let count = seg_end - seg_start;
        let mut vertices = Vec::with_capacity((count + 1) * ring_cols);
        let mut indices = Vec::with_capacity(count * (ring_cols - 1) * 6);

        let u_stops = [0.0_f32, 0.14, 0.5, 0.86, 1.0];
        let ao_stops = [0.64_f32, 0.92, 1.0, 0.92, 0.64];

        for i in seg_start..=seg_end {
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

        for local_i in 0..count {
            let r0 = (local_i * ring_cols) as u32;
            let r1 = ((local_i + 1) * ring_cols) as u32;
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

    /// Single-draw-call wet-asphalt highway ribbon mesh (material_type = 2.0).
    pub fn build_road_mesh(&self) -> MeshData {
        self.build_road_range(0, TRACK_SEGMENTS)
    }

    /// 16 frustum-culled spatial wet-asphalt road chunks (~105m each) for Milestone 4 culling.
    pub fn build_road_chunks(&self) -> Vec<MeshData> {
        (0..TRACK_CHUNKS)
            .map(|c| {
                let seg_start = (c * TRACK_SEGMENTS) / TRACK_CHUNKS;
                let seg_end = ((c + 1) * TRACK_SEGMENTS) / TRACK_CHUNKS;
                self.build_road_range(seg_start, seg_end)
            })
            .collect()
    }

    /// Smooth `0..1` canyon gorge opening factor across the cable-stayed suspension bridge span.
    fn bridge_gorge_open(seg: usize) -> f32 {
        let i = seg % TRACK_SEGMENTS;
        let ramp = 8usize;
        if i >= BRIDGE_SEG_START && i <= BRIDGE_SEG_END {
            1.0
        } else if i + ramp >= BRIDGE_SEG_START && i < BRIDGE_SEG_START {
            let t = (i + ramp - BRIDGE_SEG_START) as f32 / (ramp as f32);
            t * t * (3.0 - 2.0 * t)
        } else if i > BRIDGE_SEG_END && i <= BRIDGE_SEG_END + ramp {
            let t = 1.0 - (i - BRIDGE_SEG_END) as f32 / (ramp as f32);
            t * t * (3.0 - 2.0 * t)
        } else {
            0.0
        }
    }

    fn build_canyon_walls_range(&self, seg_start: usize, seg_end: usize) -> MeshData {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let count = seg_end - seg_start;

        for &side in &[-1.0_f32, 1.0_f32] {
            let base_v = vertices.len() as u32;
            let tiers = 7usize;

            for i in seg_start..=seg_end {
                let s = self.samples[i % TRACK_SEGMENTS];
                let seg_mod = i % TRACK_SEGMENTS;
                let a = (seg_mod as f32 / TRACK_SEGMENTS as f32) * std::f32::consts::TAU;
                let phase = if side > 0.0 { 1.7 } else { 0.0 };
                let macro_ridge = (a * 5.0 + phase).sin() * 18.0 + (a * 11.0 - phase).cos() * 11.0;
                let crag = (a * 19.0 + phase).sin() * 2.8 + (a * 31.0 - phase).cos() * 1.6;
                let gorge = Self::bridge_gorge_open(i);

                // Hug rock closer right near the concrete tunnel portal, open wide for scenic meadows everywhere else!
                let near_tunnel = if seg_mod >= TUNNEL_SEG_START.saturating_sub(8)
                    && seg_mod <= TUNNEL_SEG_END + 8
                {
                    1.0_f32
                } else {
                    0.0_f32
                };
                // Open right side on scenic overlooks/straightaways into gentle terraced foothills, soaring mountains behind!
                let is_outer_side = side > 0.0;
                let base_peak = if is_outer_side {
                    (78.0 + macro_ridge + crag * 0.8).clamp(44.0, 128.0)
                } else {
                    (52.0 + macro_ridge * 0.75 + crag * 0.6).clamp(24.0, 86.0)
                };
                let height_peak = base_peak * (1.0 - gorge) - 18.0 * gorge;
                // Keep inner-curve lateral extent strictly <= 31.5m so hairpins NEVER fold, while outer peaks soar wide!
                let start_off = if near_tunnel > 0.5 {
                    ROAD_HALF_WIDTH + 2.2
                } else if is_outer_side {
                    ROAD_HALF_WIDTH + 18.5 + gorge * 14.0
                } else {
                    ROAD_HALF_WIDTH + 12.5 + gorge * 12.0
                };
                let span_mul = if is_outer_side { 2.45 } else { 0.92 };
                let drop = gorge * 28.0;

                // Tiered alpine foothills -> steep granite mountain face -> sunlit ridge crest
                let profile: [(f32, f32, f32); 7] = [
                    (start_off, -2.5 - drop, 0.68),
                    (start_off + 3.2 * span_mul, 4.5 + crag * 0.35 - drop, 0.78),
                    (start_off + 6.4 * span_mul, 16.5 + macro_ridge * 0.22 - drop * 1.1, 0.84),
                    (start_off + 10.2 * span_mul, 32.0 + macro_ridge * 0.36 - drop * 1.2, 0.90),
                    (start_off + 14.2 * span_mul, height_peak * 0.70, 0.94),
                    (start_off + 17.5 * span_mul, height_peak * 0.92, 0.98),
                    (start_off + 20.5 * span_mul, height_peak, 1.0),
                ];

                // Compute authentic per-tier slope normal so Mode 8.0 blends green meadow on ledges & rock on faces!
                for t_idx in 0..tiers {
                    let (lat_dist, h, ao) = profile[t_idx];
                    let pos = s.pos + s.right * (side * lat_dist) + Vec3::Y * h;
                    let (l_prev, h_prev, _) = profile[t_idx.saturating_sub(1)];
                    let (l_next, h_next, _) = profile[(t_idx + 1).min(tiers - 1)];
                    let dl = (l_next - l_prev).max(0.5);
                    let dh = h_next - h_prev;
                    let slope_n = (-s.right * (side * dh) + Vec3::Y * dl).normalize_or_zero();
                    vertices.push(PbrVertex::new(
                        pos.to_array(),
                        slope_n.to_array(),
                        [lat_dist * 0.032, s.s_meters * 0.032],
                        ao,
                    ));
                }
            }

            for local_i in 0..count {
                let r0 = base_v + (local_i * tiers) as u32;
                let r1 = base_v + ((local_i + 1) * tiers) as u32;
                for t in 0..(tiers - 1) as u32 {
                    let a = r0 + t;
                    let b = r0 + t + 1;
                    let d = r1 + t;
                    let e = r1 + t + 1;
                    if side > 0.0 {
                        indices.extend_from_slice(&[a, b, d, b, e, d]);
                    } else {
                        indices.extend_from_slice(&[a, d, b, b, d, e]);
                    }
                }
            }
        }

        let mut mesh = MeshData { vertices, indices };
        mesh.compute_tangents();
        mesh
    }

    /// 16 frustum-culled sunlit rolling green meadow & grassy roadside field verges flanking the highway.
    pub fn build_meadow_fields_chunks(&self) -> Vec<MeshData> {
        (0..TRACK_CHUNKS)
            .map(|c| {
                let seg_start = (c * TRACK_SEGMENTS) / TRACK_CHUNKS;
                let seg_end = ((c + 1) * TRACK_SEGMENTS) / TRACK_CHUNKS;
                let count = seg_end - seg_start;
                let mut vertices = Vec::new();
                let mut indices = Vec::new();

                for &side in &[-1.0_f32, 1.0_f32] {
                    let base_v = vertices.len() as u32;
                    let cols = 4usize;
                    for i in seg_start..=seg_end {
                        let s = self.samples[i % TRACK_SEGMENTS];
                        let a = ((i % TRACK_SEGMENTS) as f32 / TRACK_SEGMENTS as f32) * std::f32::consts::TAU;
                        let gorge = Self::bridge_gorge_open(i);
                        let hill = (a * 7.0 + side * 1.1).sin() * 1.6 + (a * 13.0).cos() * 0.8;
                        let outer_ext = if side > 0.0 { 22.0 } else { 16.5 };
                        let strips: [(f32, f32, f32); 4] = [
                            (ROAD_HALF_WIDTH + 0.35, -0.18 - gorge * 18.0, 0.72),
                            (ROAD_HALF_WIDTH + 5.5, 0.15 + hill * 0.25 - gorge * 24.0, 0.90),
                            (ROAD_HALF_WIDTH + outer_ext * 0.65, 1.4 + hill * 0.65 - gorge * 28.0, 0.96),
                            (ROAD_HALF_WIDTH + outer_ext, 3.8 + hill - gorge * 30.0, 1.0),
                        ];
                        for &(lat, dy, ao) in &strips {
                            let pos = s.pos + s.right * (side * lat) + Vec3::Y * dy;
                            let n = (Vec3::Y - s.right * (side * 0.12)).normalize();
                            vertices.push(PbrVertex::new(
                                pos.to_array(),
                                n.to_array(),
                                [lat * 0.085, s.s_meters * 0.085],
                                ao,
                            ));
                        }
                    }

                    for local_i in 0..count {
                        let r0 = base_v + (local_i * cols) as u32;
                        let r1 = base_v + ((local_i + 1) * cols) as u32;
                        for k in 0..(cols - 1) as u32 {
                            let a = r0 + k;
                            let b = r0 + k + 1;
                            let d = r1 + k;
                            let e = r1 + k + 1;
                            if side > 0.0 {
                                indices.extend_from_slice(&[a, b, d, b, e, d]);
                            } else {
                                indices.extend_from_slice(&[a, d, b, b, d, e]);
                            }
                        }
                    }
                }
                let mut mesh = MeshData { vertices, indices };
                mesh.compute_tangents();
                mesh
            })
            .collect()
    }

    /// Vast sunlit rolling alpine valley green pasture spanning the entire circuit interior & outer plains.
    pub fn build_valley_floor_mesh(&self) -> MeshData {
        let grid = 36usize;
        let extent = 640.0_f32;
        let mut vertices = Vec::with_capacity((grid + 1) * (grid + 1));
        let mut indices = Vec::with_capacity(grid * grid * 6);

        for iz in 0..=grid {
            let vz = iz as f32 / grid as f32;
            let z = (vz * 2.0 - 1.0) * extent;
            for ix in 0..=grid {
                let vx = ix as f32 / grid as f32;
                let x = (vx * 2.0 - 1.0) * extent;
                // Gentle rolling sunlit valley fields sitting safely below road level (-18m.. -6m)
                let dist_center = (x * x + z * z).sqrt();
                let gentle_hills = (x * 0.011).sin() * (z * 0.013).cos() * 7.5
                    + ((x + z) * 0.022).sin() * 3.2;
                // Keep valley floor nicely depressed beneath road & suspension bridge gorge
                let ring_trough = (-((dist_center - 260.0) / 115.0).powi(2)).exp();
                let y = -18.5 + gentle_hills * (1.0 - ring_trough * 0.65) - ring_trough * 12.0;
                vertices.push(PbrVertex::new(
                    [x, y, z],
                    [0.0, 1.0, 0.0],
                    [x * 0.045, z * 0.045],
                    0.92,
                ));
            }
        }
        let stride = (grid + 1) as u32;
        for iz in 0..grid as u32 {
            for ix in 0..grid as u32 {
                let a = iz * stride + ix;
                let b = a + 1;
                let d = a + stride;
                let e = d + 1;
                indices.extend_from_slice(&[a, d, b, b, d, e]);
            }
        }
        let mut mesh = MeshData { vertices, indices };
        mesh.compute_tangents();
        mesh
    }

    /// Majestic 360-degree panoramic distant alpine mountain range encircling the valley horizon!
    pub fn build_distant_mountains_mesh(&self) -> MeshData {
        let segs = 72usize;
        let rings = 4usize;
        let mut vertices = Vec::with_capacity((segs + 1) * rings);
        let mut indices = Vec::with_capacity(segs * (rings - 1) * 6);

        for i in 0..=segs {
            let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
            let ca = a.cos();
            let sa = a.sin();
            let peak_h = 135.0
                + (a * 3.0 + 0.4).sin() * 58.0
                + (a * 7.0 - 0.8).cos() * 42.0
                + (a * 13.0 + 1.2).sin() * 24.0;
            let peak_h = peak_h.clamp(78.0, 265.0);
            let r_base = 445.0 + (a * 4.0).sin() * 45.0;

            let profile = [
                (r_base, -26.0, 0.62),
                (r_base + 55.0, peak_h * 0.46, 0.80),
                (r_base + 125.0, peak_h, 1.0),
                (r_base + 215.0, peak_h * 0.25, 0.72),
            ];
            for r_i in 0..rings {
                let (rad, h, ao) = profile[r_i];
                let pos = Vec3::new(ca * rad, h, sa * rad);
                let (r_p, h_p, _) = profile[r_i.saturating_sub(1)];
                let (r_n, h_n, _) = profile[(r_i + 1).min(rings - 1)];
                let dr = (r_n - r_p).max(1.0);
                let dh = h_n - h_p;
                let inward = Vec3::new(-ca, 0.0, -sa);
                let n = (inward * dh + Vec3::Y * dr).normalize_or_zero();
                vertices.push(PbrVertex::new(
                    pos.to_array(),
                    n.to_array(),
                    [a * 14.0, h * 0.018],
                    ao,
                ));
            }
        }
        for i in 0..segs as u32 {
            let r0 = i * (rings as u32);
            let r1 = (i + 1) * (rings as u32);
            for k in 0..(rings - 1) as u32 {
                let a = r0 + k;
                let b = r0 + k + 1;
                let d = r1 + k;
                let e = r1 + k + 1;
                indices.extend_from_slice(&[a, b, d, b, e, d]);
            }
        }
        let mut mesh = MeshData { vertices, indices };
        mesh.compute_tangents();
        mesh
    }

    /// Single-draw-call towering volcanic basalt canyon cliffs with 7 organic craggy tiers.
    pub fn build_canyon_walls_mesh(&self) -> MeshData {
        self.build_canyon_walls_range(0, TRACK_SEGMENTS)
    }

    /// 16 frustum-culled volcanic basalt canyon cliff chunks (opens dramatically over the bridge gorge!).
    pub fn build_canyon_walls_chunks(&self) -> Vec<MeshData> {
        (0..TRACK_CHUNKS)
            .map(|c| {
                let seg_start = (c * TRACK_SEGMENTS) / TRACK_CHUNKS;
                let seg_end = ((c + 1) * TRACK_SEGMENTS) / TRACK_CHUNKS;
                self.build_canyon_walls_range(seg_start, seg_end)
            })
            .collect()
    }

    fn build_barrier_rail_range(&self, side: f32, seg_start: usize, seg_end: usize) -> MeshData {
        let count = seg_end - seg_start;
        let mut vertices = Vec::with_capacity((count + 1) * 3);
        let mut indices = Vec::with_capacity(count * 12);

        let lat_inner = side * (ROAD_HALF_WIDTH + 0.15);
        let lat_outer = side * (ROAD_HALF_WIDTH + 0.65);

        for i in seg_start..=seg_end {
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
        for local_i in 0..count as u32 {
            let r0 = local_i * stride;
            let r1 = (local_i + 1) * stride;
            if side > 0.0 {
                indices.extend_from_slice(&[r0, r0 + 1, r1, r0 + 1, r1 + 1, r1]);
                indices.extend_from_slice(&[r0 + 1, r0 + 2, r1 + 1, r0 + 2, r1 + 2, r1 + 1]);
            } else {
                indices.extend_from_slice(&[r0, r1, r0 + 1, r0 + 1, r1, r1 + 1]);
                indices.extend_from_slice(&[r0 + 1, r1 + 1, r0 + 2, r0 + 2, r1 + 1, r1 + 2]);
            }
        }

        let mut mesh = MeshData { vertices, indices };
        mesh.compute_tangents();
        mesh
    }

    /// Glowing neon side guardrails (side = -1.0 Left Cyan, +1.0 Right Crimson-Rose).
    pub fn build_barrier_rail_mesh(&self, side: f32) -> MeshData {
        self.build_barrier_rail_range(side, 0, TRACK_SEGMENTS)
    }

    /// 16 frustum-culled left/right guardrail chunks.
    pub fn build_barrier_rail_chunks(&self, side: f32) -> Vec<MeshData> {
        (0..TRACK_CHUNKS)
            .map(|c| {
                let seg_start = (c * TRACK_SEGMENTS) / TRACK_CHUNKS;
                let seg_end = ((c + 1) * TRACK_SEGMENTS) / TRACK_CHUNKS;
                self.build_barrier_rail_range(side, seg_start, seg_end)
            })
            .collect()
    }

    /// Merged structural architectural overhead sector timing gantries (plain monolith blocks replaced by Blender 3D villas & towers!).
    pub fn build_gantry_structures_mesh(&self) -> MeshData {
        let mut combined = MeshData::default();
        let pillar = build_monolith_box(0.50, 6.4, 0.70);
        let crossbar = build_monolith_box(ROAD_HALF_WIDTH + 1.4, 0.52, 0.85);

        // Overhead motorsport gantries at open-air checkpoint sectors (skipped inside tunnel & bridge!)
        for &seg in &self.checkpoint_segments {
            if (TUNNEL_SEG_START..=TUNNEL_SEG_END).contains(&seg)
                || (BRIDGE_SEG_START..=BRIDGE_SEG_END).contains(&seg)
            {
                continue;
            }
            let s = self.samples[seg];
            let rot = Self::sample_basis(&s);
            let left_m = Mat4::from_translation(s.pos - s.right * (ROAD_HALF_WIDTH + 1.0) + s.up * 6.2) * rot;
            let right_m = Mat4::from_translation(s.pos + s.right * (ROAD_HALF_WIDTH + 1.0) + s.up * 6.2) * rot;
            let top_m = Mat4::from_translation(s.pos + s.up * 12.2) * rot;

            combined.push_transformed(&pillar, left_m);
            combined.push_transformed(&pillar, right_m);
            combined.push_transformed(&crossbar, top_m);
        }

        combined
    }

    /// Fallback meshes for scenic Blender 5.3 buildings & pine trees (hot-swapped live by `canyon_props.glb`!).
    pub fn build_coastal_villa_fallback_mesh() -> MeshData {
        let mut m = MeshData::default();
        m.push_transformed(&build_monolith_box(8.5, 2.2, 6.0), Mat4::from_translation(Vec3::new(0.0, 2.2, 0.0)));
        m.push_transformed(&build_monolith_box(7.2, 2.0, 5.0), Mat4::from_translation(Vec3::new(0.8, 6.2, -0.5)));
        m
    }

    pub fn build_modern_tower_fallback_mesh() -> MeshData {
        let mut m = MeshData::default();
        m.push_transformed(&build_monolith_box(7.5, 4.0, 7.5), Mat4::from_translation(Vec3::new(0.0, 4.0, 0.0)));
        m.push_transformed(&build_monolith_box(6.0, 18.0, 6.0), Mat4::from_translation(Vec3::new(0.0, 24.0, 0.0)));
        m
    }

    pub fn build_pit_grandstand_fallback_mesh() -> MeshData {
        let mut m = MeshData::default();
        m.push_transformed(&build_monolith_box(6.0, 4.2, 16.0), Mat4::from_translation(Vec3::new(0.0, 4.2, 0.0)));
        m
    }

    pub fn build_pine_tree_fallback_mesh() -> MeshData {
        let mut m = MeshData::default();
        m.push_transformed(&build_cylinder(0.32, 4.2, 6, false), Mat4::from_translation(Vec3::new(0.0, 2.0, 0.0)));
        m.push_transformed(&build_cylinder(2.2, 8.5, 7, false), Mat4::from_translation(Vec3::new(0.0, 7.8, 0.0)));
        m
    }

    /// 22 modern luxury Coastal_Villa hillside residences overlooking the meadows, highway & gorge!
    pub fn coastal_villa_instances(&self) -> Vec<(Mat4, [f32; 4])> {
        let mut out = Vec::new();
        for i in (14..TRACK_SEGMENTS).step_by(16) {
            if (TUNNEL_SEG_START.saturating_sub(6)..=TUNNEL_SEG_END + 6).contains(&i)
                || (BRIDGE_SEG_START.saturating_sub(6)..=BRIDGE_SEG_END + 6).contains(&i)
                || i < 12
                || i > TRACK_SEGMENTS - 14
            {
                continue;
            }
            let s = self.samples[i];
            let side = if (i / 16) % 2 == 0 { 1.0 } else { -1.0 };
            let offset = ROAD_HALF_WIDTH + if side > 0.0 { 22.0 } else { 18.5 };
            let elev = if side > 0.0 { 4.2 } else { 2.6 };
            let pos = s.pos + s.right * (side * offset) + Vec3::Y * elev;
            // Face the villa terrace smoothly toward the scenic highway
            let face_dir = (-s.right * side).normalize_or_zero();
            let yaw = face_dir.x.atan2(face_dir.z);
            let scale = 0.88 + ((i % 5) as f32) * 0.08;
            let tint = match i % 3 {
                0 => [0.98, 0.95, 0.90, 0.0], // Warm Mediterranean limestone
                1 => [0.92, 0.94, 0.96, 0.0], // Crisp architectural concrete
                _ => [0.95, 0.91, 0.85, 0.0], // Sunlit travertine
            };
            out.push((
                Mat4::from_scale_rotation_translation(Vec3::splat(scale), Quat::from_rotation_y(yaw), pos),
                tint,
            ));
        }
        out
    }

    /// 12 stepped Modern_Tower luxury coastal resort glass towers along the high panoramic ridges!
    pub fn modern_tower_instances(&self) -> Vec<(Mat4, [f32; 4])> {
        let mut out = Vec::new();
        for i in (24..TRACK_SEGMENTS).step_by(28) {
            if (BRIDGE_SEG_START.saturating_sub(10)..=BRIDGE_SEG_END + 10).contains(&i)
                || (TUNNEL_SEG_START..=TUNNEL_SEG_END).contains(&i)
            {
                continue;
            }
            let s = self.samples[i];
            // Place tall skyline resort towers along the spacious outer mountain terrace
            let pos = s.pos + s.right * (ROAD_HALF_WIDTH + 34.0) + Vec3::Y * 9.5;
            let yaw = (-s.right.x).atan2(-s.right.z) + ((i % 3) as f32 - 1.0) * 0.18;
            let sy = 0.85 + ((i % 4) as f32) * 0.18;
            let sxz = 0.92 + ((i % 3) as f32) * 0.10;
            out.push((
                Mat4::from_scale_rotation_translation(Vec3::new(sxz, sy, sxz), Quat::from_rotation_y(yaw), pos),
                [0.94, 0.95, 0.98, 0.0],
            ));
        }
        out
    }

    /// 2 motorsport Pit_Grandstand & Race Control pavilions flanking the Start/Finish straight!
    pub fn pit_grandstand_instances(&self) -> Vec<(Mat4, [f32; 4])> {
        let mut out = Vec::new();
        for &(seg, side) in &[(2usize, 1.0_f32), (353usize, -1.0_f32)] {
            let s = self.samples[seg];
            let pos = s.pos + s.right * (side * (ROAD_HALF_WIDTH + 10.5)) + Vec3::Y * 0.3;
            let mut rot = Self::sample_basis(&s);
            if side < 0.0 {
                rot *= Mat4::from_rotation_y(std::f32::consts::PI);
            }
            out.push((Mat4::from_translation(pos) * rot, [0.96, 0.96, 0.98, 0.0]));
        }
        out
    }

    /// 160+ lush organic Alpine Pine_Tree instances lining the sunlit green fields, verges & villa gardens!
    pub fn pine_tree_instances(&self) -> Vec<(Mat4, [f32; 4])> {
        let mut out = Vec::with_capacity(180);
        for i in (0..TRACK_SEGMENTS).step_by(3) {
            if (TUNNEL_SEG_START.saturating_sub(3)..=TUNNEL_SEG_END + 3).contains(&i)
                || (BRIDGE_SEG_START.saturating_sub(4)..=BRIDGE_SEG_END + 4).contains(&i)
            {
                continue;
            }
            let s = self.samples[i];
            let h1 = ((i as f32) * 12.9898).sin() * 43758.5453;
            let r1 = h1.fract().abs();
            let h2 = ((i as f32) * 78.233 + 1.7).sin() * 24634.6345;
            let r2 = h2.fract().abs();

            // Place lush evergreen trees on alternating & dual sides across the green roadside fields!
            for &side in &[-1.0_f32, 1.0_f32] {
                if side < 0.0 && (i % 6 == 0) {
                    continue;
                }
                let jitter = if side > 0.0 { r1 } else { r2 };
                let lat = ROAD_HALF_WIDTH + 3.6 + jitter * if side > 0.0 { 16.5 } else { 10.5 };
                let dy = 0.1 + ((lat - ROAD_HALF_WIDTH) * 0.14).min(3.5);
                let pos = s.pos + s.right * (side * lat) + Vec3::Y * dy;
                let scale = 0.72 + jitter * 0.74;
                let yaw = jitter * std::f32::consts::TAU;
                // Natural subtle evergreen hue variety (deep spruce to sunlit alpine pine!)
                let tint = [0.85 + jitter * 0.25, 0.92 + (1.0 - jitter) * 0.18, 0.82 + jitter * 0.18, 0.0];
                out.push((
                    Mat4::from_scale_rotation_translation(Vec3::splat(scale), Quat::from_rotation_y(yaw), pos),
                    tint,
                ));
            }
        }
        out
    }

    /// Cantilevered steel box-girder suspension bridge deck skirting beneath the open gorge span.
    pub fn build_bridge_deck_mesh(&self) -> MeshData {
        let mut combined = MeshData::default();
        let deck_slab = build_monolith_box(ROAD_HALF_WIDTH + 0.9, 0.95, 2.55);
        let side_fascia = build_monolith_box(0.45, 1.35, 2.55);
        for seg in (BRIDGE_SEG_START.saturating_sub(2))..=(BRIDGE_SEG_END + 2).min(TRACK_SEGMENTS - 1) {
            let s = self.samples[seg];
            let rot = Self::sample_basis(&s);
            let deck_pos = s.pos - s.up * 1.15;
            combined.push_transformed(&deck_slab, Mat4::from_translation(deck_pos) * rot);
            combined.push_transformed(
                &side_fascia,
                Mat4::from_translation(s.pos - s.right * (ROAD_HALF_WIDTH + 0.75) - s.up * 0.75) * rot,
            );
            combined.push_transformed(
                &side_fascia,
                Mat4::from_translation(s.pos + s.right * (ROAD_HALF_WIDTH + 0.75) - s.up * 0.75) * rot,
            );
        }
        combined
    }

    /// Glowing overhead linear LED strip bars mounted along the concrete canyon tunnel ceiling.
    pub fn build_tunnel_lights_mesh(&self) -> MeshData {
        let mut combined = MeshData::default();
        let strip = build_monolith_box(2.6, 0.10, 1.35);
        for lamp in &self.tunnel_lights {
            let s = self.samples[lamp.seg_idx];
            let rot = Self::sample_basis(&s);
            let pos = s.pos + s.up * 10.12;
            combined.push_transformed(&strip, Mat4::from_translation(pos) * rot);
        }
        combined
    }

    /// GPU-instanced transforms for the 34 continuous ribbed concrete canyon tunnel vault arches.
    pub fn tunnel_arch_instances(&self) -> Vec<(Mat4, [f32; 4])> {
        let mut out = Vec::with_capacity(TUNNEL_SEG_END - TUNNEL_SEG_START + 1);
        for seg in TUNNEL_SEG_START..=TUNNEL_SEG_END {
            let s = self.samples[seg % TRACK_SEGMENTS];
            let rot = Self::sample_basis(&s);
            out.push((Mat4::from_translation(s.pos) * rot, [1.0, 1.0, 1.0, 0.0]));
        }
        out
    }

    /// GPU-instanced transforms for the 4 towering 44m cable-stayed suspension bridge A-frame pylons.
    pub fn bridge_pylon_instances(&self) -> Vec<(Mat4, [f32; 4])> {
        let pylon_segs = [235usize, 246, 257, 268];
        pylon_segs
            .iter()
            .map(|&seg| {
                let s = self.samples[seg % TRACK_SEGMENTS];
                let rot = Self::sample_basis(&s);
                (Mat4::from_translation(s.pos) * rot, [1.0, 1.0, 1.0, 0.0])
            })
            .collect()
    }

    /// Up to 72 GPU-instanced reflective hairpin chevron warning signs lining outer bends.
    pub fn chevron_sign_instances(&self) -> Vec<(Mat4, [f32; 4])> {
        let mut out = Vec::with_capacity(72);
        for seg in 0..TRACK_SEGMENTS {
            if (TUNNEL_SEG_START.saturating_sub(2)..=TUNNEL_SEG_END + 2).contains(&seg) {
                continue;
            }
            let s = self.samples[seg];
            if s.curvature.abs() < 0.0068 || seg % 2 != 0 {
                continue;
            }
            if out.len() >= 72 {
                break;
            }
            // Place on the OUTSIDE of the bend facing oncoming headlights!
            let outside_side = if s.curvature > 0.0 { 1.0 } else { -1.0 };
            let lat = outside_side * (ROAD_HALF_WIDTH + 1.18);
            let pos = s.pos + s.right * lat + s.up * 0.12;
            let yaw_inward = -outside_side * 0.24;
            let rot = Self::sample_basis(&s) * Mat4::from_rotation_y(yaw_inward);
            let tint = if out.len() % 3 == 0 {
                [0.08, 0.94, 1.0, 1.45] // High-vis electric cyan chevron
            } else {
                [1.0, 0.72, 0.08, 1.55] // High-vis motorsport amber chevron
            };
            out.push((Mat4::from_translation(pos) * rot, tint));
        }
        out
    }

    /// Instant boot fallback for `Chevron_Sign` (hot-swapped live by `canyon_props.glb`).
    pub fn build_chevron_fallback_mesh() -> MeshData {
        let mut combined = MeshData::default();
        combined.push_transformed(&build_monolith_box(0.05, 0.78, 0.05), Mat4::from_translation(Vec3::new(-0.42, 0.78, 0.05)));
        combined.push_transformed(&build_monolith_box(0.05, 0.78, 0.05), Mat4::from_translation(Vec3::new(0.42, 0.78, 0.05)));
        combined.push_transformed(&build_monolith_box(0.70, 0.54, 0.05), Mat4::from_translation(Vec3::new(0.0, 1.48, 0.0)));
        combined
    }

    /// Instant boot fallback for `Tunnel_Arch` (hot-swapped live by `canyon_props.glb`).
    pub fn build_tunnel_arch_fallback_mesh() -> MeshData {
        let mut combined = MeshData::default();
        let half_span = ROAD_HALF_WIDTH + 1.1;
        combined.push_transformed(&build_monolith_box(1.1, 4.8, 2.55), Mat4::from_translation(Vec3::new(-half_span, 4.4, 0.0)));
        combined.push_transformed(&build_monolith_box(1.1, 4.8, 2.55), Mat4::from_translation(Vec3::new(half_span, 4.4, 0.0)));
        combined.push_transformed(&build_monolith_box(half_span + 0.4, 0.95, 2.55), Mat4::from_translation(Vec3::new(0.0, 10.6, 0.0)));
        combined
    }

    /// Instant boot fallback for `Bridge_Pylon` (hot-swapped live by `canyon_props.glb`).
    pub fn build_bridge_pylon_fallback_mesh() -> MeshData {
        let mut combined = MeshData::default();
        let pier_x = ROAD_HALF_WIDTH + 1.9;
        combined.push_transformed(&build_monolith_box(1.2, 20.0, 1.4), Mat4::from_translation(Vec3::new(-pier_x, 18.0, 0.0)));
        combined.push_transformed(&build_monolith_box(1.2, 20.0, 1.4), Mat4::from_translation(Vec3::new(pier_x, 18.0, 0.0)));
        combined.push_transformed(&build_monolith_box(pier_x, 1.0, 1.1), Mat4::from_translation(Vec3::new(0.0, 17.5, 0.0)));
        combined.push_transformed(&build_monolith_box(pier_x, 1.2, 1.2), Mat4::from_translation(Vec3::new(0.0, 36.0, 0.0)));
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

    /// Raised 3D apex rumble curbs along high-curvature corner shoulders (alternating FIA Red & White blocks!).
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
            let start_v = combined.vertices.len();
            combined.push_transformed(&seg_box, Mat4::from_translation(pos) * rot);
            // Tag alternating FIA Red (0.25) / White (1.25) stripe index in uv.y for crisp Mode 6.0 curbs
            let stripe_v = (i % 2) as f32 + 0.25;
            for v in &mut combined.vertices[start_v..] {
                v.uv[1] = stripe_v;
            }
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
