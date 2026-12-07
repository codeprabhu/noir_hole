use crate::renderer::cpu::ray_march::RayMarchConfig;

/// Quality configuration derived from QualityPreset.
#[derive(Clone, Copy, Debug)]
pub struct QualityConfig {
    pub max_ray_steps: u32,
    pub adaptive_steps: bool,
}

impl QualityConfig {
    pub fn from_preset(preset: crate::config::QualityPreset) -> Self {
        match preset {
            crate::config::QualityPreset::Low => Self {
                max_ray_steps: 64,
                adaptive_steps: true,
            },
            crate::config::QualityPreset::Medium => Self {
                max_ray_steps: 128,
                adaptive_steps: true,
            },
            crate::config::QualityPreset::High => Self {
                max_ray_steps: 256,
                adaptive_steps: true,
            },
            crate::config::QualityPreset::Ultra => Self {
                max_ray_steps: 512,
                adaptive_steps: true,
            },
        }
    }

    pub fn to_ray_march_config(&self) -> RayMarchConfig {
        RayMarchConfig {
            max_steps: self.max_ray_steps,
            adaptive: self.adaptive_steps,
            ..Default::default()
        }
    }
}
