use glam::{Mat4, Quat, Vec3};

use crate::track::CyberCanyonTrack;

#[derive(Clone, Copy, Debug)]
pub struct GhostKeyframe {
    pub t_sec: f32,
    pub pos: Vec3,
    pub yaw: f32,
    pub roll: f32,
}

#[derive(Clone, Debug, Default)]
pub struct GhostRecording {
    pub score: u32,
    pub duration_sec: f32,
    pub frames: Vec<GhostKeyframe>,
}

impl GhostRecording {
    /// Generates a smooth Studio Par Ghost (~64s 2-lap pace) so players always
    /// have a translucent holographic rival to chase on their very first run.
    pub fn build_studio_par_ghost(track: &CyberCanyonTrack) -> Self {
        let lap_duration = 32.0_f32;
        let total_duration = lap_duration * 2.0;
        let step_sec = 0.15_f32;
        let count = (total_duration / step_sec).ceil() as usize;
        let mut frames = Vec::with_capacity(count + 1);

        for i in 0..=count {
            let t = (i as f32) * step_sec;
            let progress = (t / lap_duration) * track.total_length_m;
            let sample = track.sample_at_s(progress);

            // Artistic racing line hugging inside apexes with subtle stylized drift slip
            let apex_lat = (-sample.curvature * 190.0).clamp(-4.8, 4.8);
            let pos = sample.pos + sample.right * apex_lat + sample.up * 0.12;
            let base_yaw = sample.forward.x.atan2(sample.forward.z);
            let drift_slip = (-sample.curvature * 9.5).clamp(-0.34, 0.34);

            frames.push(GhostKeyframe {
                t_sec: t,
                pos,
                yaw: base_yaw + drift_slip,
                roll: sample.bank_rad + drift_slip * 0.2,
            });
        }

        Self {
            score: 18_500,
            duration_sec: total_duration,
            frames,
        }
    }

    pub fn sample_matrix(&self, t_sec: f32) -> Option<Mat4> {
        if self.frames.len() < 2 {
            return None;
        }
        let clamped_t = t_sec.clamp(0.0, self.frames.last()?.t_sec);
        let idx = self
            .frames
            .partition_point(|f| f.t_sec <= clamped_t)
            .saturating_sub(1)
            .min(self.frames.len() - 2);

        let a = self.frames[idx];
        let b = self.frames[idx + 1];
        let span = (b.t_sec - a.t_sec).max(0.001);
        let frac = ((clamped_t - a.t_sec) / span).clamp(0.0, 1.0);

        let pos = a.pos.lerp(b.pos, frac);
        let qa = Quat::from_rotation_y(a.yaw) * Quat::from_rotation_z(a.roll);
        let qb = Quat::from_rotation_y(b.yaw) * Quat::from_rotation_z(b.roll);
        let rot = qa.slerp(qb, frac);
        Some(Mat4::from_rotation_translation(rot, pos))
    }

    /// Compact ASCII serialization for Supabase Cloud Save (`player_saves` JSON slot).
    /// Quantized to 0.1m precision (~4 KB for a full 65-second ghost).
    pub fn serialize_compact(&self) -> String {
        let mut out = format!(
            "{{\"v\":1,\"score\":{},\"dur\":{:.2},\"f\":[",
            self.score, self.duration_sec
        );
        for (i, f) in self.frames.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "[{:.2},{:.1},{:.1},{:.1},{:.2},{:.2}]",
                f.t_sec, f.pos.x, f.pos.y, f.pos.z, f.yaw, f.roll
            ));
        }
        out.push_str("]}");
        out
    }

    pub fn parse_compact(raw: &str) -> Option<Self> {
        let score = extract_num(raw, "\"score\":")? as u32;
        let duration_sec = extract_num(raw, "\"dur\":")?;
        let f_start = raw.find("\"f\":[")? + 5;
        let rest = &raw[f_start..];
        let mut frames = Vec::new();
        let mut i = 0usize;
        let bytes = rest.as_bytes();

        while i < bytes.len() {
            if bytes[i] == b'[' {
                if let Some(end_rel) = rest[i + 1..].find(']') {
                    let slice = &rest[i + 1..i + 1 + end_rel];
                    let nums: Vec<f32> = slice
                        .split(',')
                        .filter_map(|s| s.trim().parse::<f32>().ok())
                        .collect();
                    if nums.len() == 6 {
                        frames.push(GhostKeyframe {
                            t_sec: nums[0],
                            pos: Vec3::new(nums[1], nums[2], nums[3]),
                            yaw: nums[4],
                            roll: nums[5],
                        });
                    }
                    i += end_rel + 2;
                    continue;
                }
            }
            if bytes[i] == b'}' {
                break;
            }
            i += 1;
        }

        if frames.len() >= 2 {
            Some(Self {
                score,
                duration_sec,
                frames,
            })
        } else {
            None
        }
    }
}

fn extract_num(s: &str, key: &str) -> Option<f32> {
    let start = s.find(key)? + key.len();
    let tail = &s[start..];
    let end = tail
        .find(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
        .unwrap_or(tail.len());
    tail[..end].parse::<f32>().ok()
}

pub struct GhostRecorder {
    next_sample_sec: f32,
    frames: Vec<GhostKeyframe>,
}

impl GhostRecorder {
    pub fn new() -> Self {
        Self {
            next_sample_sec: 0.0,
            frames: Vec::with_capacity(512),
        }
    }

    pub fn reset(&mut self) {
        self.next_sample_sec = 0.0;
        self.frames.clear();
    }

    pub fn maybe_record(&mut self, t_sec: f32, pos: Vec3, yaw: f32, roll: f32) {
        if t_sec >= self.next_sample_sec && self.frames.len() < 1200 {
            self.next_sample_sec = t_sec + 0.15;
            self.frames.push(GhostKeyframe {
                t_sec,
                pos,
                yaw,
                roll,
            });
        }
    }

    pub fn finish(&self, score: u32, duration_sec: f32) -> GhostRecording {
        GhostRecording {
            score,
            duration_sec,
            frames: self.frames.clone(),
        }
    }
}
