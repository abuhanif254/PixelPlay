/// Fixed-timestep accumulator + dynamic resolution scaler protecting locked 60 FPS.
pub struct FramePacer {
    pub fixed_dt: f32,
    accumulator: f32,
    rolling_frame_ms: f32,
    pub render_scale: f32,
    sample_count: u32,
    scale_dirty: bool,
}

impl FramePacer {
    pub fn new(target_fps: u32) -> Self {
        Self {
            fixed_dt: 1.0 / (target_fps.max(30) as f32),
            accumulator: 0.0,
            rolling_frame_ms: 16.6,
            render_scale: 1.0,
            sample_count: 0,
            scale_dirty: false,
        }
    }

    /// Advances the fixed-timestep accumulator and returns how many deterministic
    /// simulation ticks should run this frame (clamped to prevent spiral-of-death).
    pub fn advance(&mut self, raw_dt_sec: f32) -> u32 {
        let clamped_dt = raw_dt_sec.clamp(0.001, 0.05);
        self.accumulator += clamped_dt;

        let frame_ms = (raw_dt_sec * 1000.0).clamp(4.0, 100.0);
        self.rolling_frame_ms = self.rolling_frame_ms * 0.90 + frame_ms * 0.10;
        self.sample_count += 1;

        // Every ~28 frames, smoothly step internal HDR render scale with hysteresis
        // so integrated GPUs and laptops lock quickly onto 60 FPS without oscillating.
        if self.sample_count >= 28 {
            self.sample_count = 0;
            let prev = self.render_scale;
            if self.rolling_frame_ms > 22.0 && self.render_scale > 0.62 {
                self.render_scale = (self.render_scale - 0.08).max(0.62);
            } else if self.rolling_frame_ms > 18.0 && self.render_scale > 0.65 {
                self.render_scale = (self.render_scale - 0.05).max(0.65);
            } else if self.rolling_frame_ms < 13.5 && self.render_scale < 1.0 {
                self.render_scale = (self.render_scale + 0.05).min(1.0);
            }
            if (self.render_scale - prev).abs() > 0.001 {
                self.scale_dirty = true;
            }
        }

        let mut steps = 0u32;
        while self.accumulator >= self.fixed_dt && steps < 2 {
            self.accumulator -= self.fixed_dt;
            steps += 1;
        }
        // Drain excess accumulator backlog on slow spikes to prevent physics spiral-of-death
        if self.accumulator > self.fixed_dt * 2.0 {
            self.accumulator = self.fixed_dt;
        }
        steps
    }

    /// Returns `Some(new_scale)` once whenever adaptive resolution stepped.
    pub fn take_scale_update(&mut self) -> Option<f32> {
        if self.scale_dirty {
            self.scale_dirty = false;
            Some(self.render_scale)
        } else {
            None
        }
    }

    #[inline]
    pub fn rolling_fps(&self) -> u32 {
        (1000.0 / self.rolling_frame_ms.max(1.0)).round() as u32
    }

    #[inline]
    pub fn rolling_frame_ms(&self) -> f32 {
        self.rolling_frame_ms
    }
}
