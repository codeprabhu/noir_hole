use crate::renderer::cpu::ray_march::RayMarchConfig;

/// Quality configuration derived from QualityPreset.
#[derive(Clone, Copy, Debug)]
pub struct QualityConfig {
    pub max_ray_steps: u32,
    pub adaptive_steps: bool,
    /// Maximum angular progress (radians) per integration step.
    pub max_dphi: f32,
    /// Maximum radial progress (in M) per integration step.
    pub max_dr: f32,
}

impl QualityConfig {
    /// Integration budgets per preset.
    ///
    /// Quality is expressed as the *progress bounds* on each step rather than
    /// as a raw step count: smaller bounds mean the trajectory is sampled more
    /// densely exactly where it curves hardest (near the photon sphere), which
    /// is what turns a thin lensed smudge into a clean arc. The step ceiling is
    /// only a safety net — a ray that falls in, turns around and comes back out
    /// needs roughly 100–130 steps, so every tier stays above that.
    pub fn from_preset(preset: crate::config::QualityPreset) -> Self {
        match preset {
            crate::config::QualityPreset::Low => Self {
                max_ray_steps: 192,
                adaptive_steps: true,
                max_dphi: 0.20,
                max_dr: 0.70,
            },
            crate::config::QualityPreset::Medium => Self {
                max_ray_steps: 320,
                adaptive_steps: true,
                max_dphi: 0.14,
                max_dr: 0.55,
            },
            crate::config::QualityPreset::High => Self {
                max_ray_steps: 512,
                adaptive_steps: true,
                max_dphi: 0.10,
                max_dr: 0.42,
            },
            crate::config::QualityPreset::Ultra => Self {
                max_ray_steps: 1024,
                adaptive_steps: true,
                max_dphi: 0.06,
                max_dr: 0.28,
            },
        }
    }

    pub fn to_ray_march_config(&self) -> RayMarchConfig {
        RayMarchConfig {
            max_steps: self.max_ray_steps,
            adaptive: self.adaptive_steps,
            max_dphi: self.max_dphi,
            max_dr: self.max_dr,
            ..Default::default()
        }
    }
}
