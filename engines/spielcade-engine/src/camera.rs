use glam::{Mat4, Vec3};

/// Smoothly damped 3D orbit or direct look-at chase camera for Spielcade `wgpu` titles.
pub struct Camera {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub fov_y_rad: f32,
    pub aspect: f32,
    pub near: f32,
    pub far: f32,
    pub override_eye: Option<Vec3>,
    pub up: Vec3,
}

impl Camera {
    pub fn new(aspect: f32) -> Self {
        Self {
            target: Vec3::new(0.0, 0.9, 0.0),
            yaw: 0.45,
            pitch: 0.34,
            distance: 6.4,
            fov_y_rad: 48.0_f32.to_radians(),
            aspect: aspect.max(0.1),
            near: 0.1,
            far: 420.0,
            override_eye: None,
            up: Vec3::Y,
        }
    }

    /// Switches camera into direct chase / cinematic look-at mode.
    pub fn set_look_at(&mut self, eye: Vec3, target: Vec3, up: Vec3) {
        self.override_eye = Some(eye);
        self.target = target;
        self.up = up.normalize_or_zero();
        if self.up.length_squared() < 0.01 {
            self.up = Vec3::Y;
        }
    }

    pub fn eye_position(&self) -> Vec3 {
        if let Some(eye) = self.override_eye {
            return eye;
        }
        let cos_p = self.pitch.cos();
        let offset = Vec3::new(
            self.distance * cos_p * self.yaw.sin(),
            self.distance * self.pitch.sin(),
            self.distance * cos_p * self.yaw.cos(),
        );
        self.target + offset
    }

    pub fn view_projection(&self) -> Mat4 {
        let eye = self.eye_position();
        let view = Mat4::look_at_rh(eye, self.target, self.up);
        let proj = Mat4::perspective_rh(self.fov_y_rad, self.aspect.max(0.1), self.near, self.far);
        proj * view
    }
}
