use crate::config::{CAMERA_DISTANCE_MAX, CAMERA_DISTANCE_MIN, CameraConfig};
use crate::math::{Ray, Vec3};

#[derive(Debug, Clone)]
pub struct Camera {
    pub distance: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub vertical_fov: f32, // radians
}

impl Camera {
    pub fn new(config: &CameraConfig) -> Self {
        Self {
            distance: config
                .distance
                .clamp(CAMERA_DISTANCE_MIN, CAMERA_DISTANCE_MAX),
            yaw: config.yaw,
            pitch: config.pitch.clamp(-1.45, 1.45),
            vertical_fov: config.vertical_fov_deg.to_radians(),
        }
    }

    pub fn position(&self) -> Vec3 {
        let horizontal = self.distance * self.pitch.cos();
        Vec3::new(
            horizontal * self.yaw.sin(),
            self.distance * self.pitch.sin(),
            horizontal * self.yaw.cos(),
        )
    }

    pub fn frame(&self, width: u32, height: u32) -> CameraFrame {
        let origin = self.position();
        let forward = (Vec3::ZERO - origin).normalized();
        let right = forward.cross(Vec3::Y).normalized();
        let up = right.cross(forward).normalized();

        CameraFrame {
            origin,
            forward,
            right,
            up,
            aspect: width as f32 / height as f32,
            tan_half_fov: (self.vertical_fov * 0.5).tan(),
        }
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw += dx;
        self.pitch = (self.pitch + dy).clamp(-1.45, 1.45);
    }

    pub fn zoom(&mut self, amount: f32) {
        self.distance = (self.distance + amount).clamp(CAMERA_DISTANCE_MIN, CAMERA_DISTANCE_MAX);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CameraFrame {
    pub origin: Vec3,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub aspect: f32,
    pub tan_half_fov: f32,
}

impl CameraFrame {
    pub fn generate_ray(&self, ndc_x: f32, ndc_y: f32) -> Ray {
        let dir = (self.forward + self.right * ndc_x + self.up * ndc_y).normalized();
        Ray::new(self.origin, dir)
    }
}
