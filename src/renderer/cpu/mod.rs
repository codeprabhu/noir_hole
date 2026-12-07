pub mod compositing;
pub mod disk_shader;
pub mod ray_march;
pub mod starfield;

use crate::camera::CameraFrame;
use crate::physics::PhysicsParams;
use crate::renderer::backend::{BackendCapabilities, FrameBuffer, RenderBackend};
use crate::scene::Scene;

/// CPU-based renderer implementation.
pub struct CpuRenderer {
    config: RayMarchConfig,
    shader_params: disk_shader::DiskShaderParams,
    starfield_config: starfield::StarfieldConfig,
    compositing_config: CompositingConfig,
    frame_count: u32,
    master_seed: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct RayMarchConfig {
    pub max_steps: u32,
    pub adaptive: bool,
    pub min_step: f32,
    pub max_step: f32,
    pub error_tolerance: f32,
}

impl Default for RayMarchConfig {
    fn default() -> Self {
        Self {
            max_steps: 256,
            adaptive: true,
            min_step: 0.01,
            max_step: 0.5,
            error_tolerance: 1e-3,
        }
    }
}

impl From<RayMarchConfig> for crate::physics::geodesic::GeodesicConfig {
    fn from(cfg: RayMarchConfig) -> Self {
        crate::physics::geodesic::GeodesicConfig {
            max_steps: cfg.max_steps,
            adaptive: cfg.adaptive,
            min_step: cfg.min_step,
            max_step: cfg.max_step,
            error_tolerance: cfg.error_tolerance,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CompositingConfig {
    pub tone_mapping: compositing::ToneMapping,
    pub vignette_strength: f32,
    pub grain_strength: f32,
}

impl Default for CompositingConfig {
    fn default() -> Self {
        Self {
            tone_mapping: compositing::ToneMapping::Aces,
            vignette_strength: 0.3,
            grain_strength: 0.0,
        }
    }
}

impl CpuRenderer {
    pub fn new() -> Self {
        Self {
            config: RayMarchConfig::default(),
            shader_params: disk_shader::DiskShaderParams::default(),
            starfield_config: starfield::StarfieldConfig::default(),
            compositing_config: CompositingConfig::default(),
            frame_count: 0,
            master_seed: 0,
        }
    }

    pub fn with_config(
        ray_march: RayMarchConfig,
        shader: disk_shader::DiskShaderParams,
        starfield: starfield::StarfieldConfig,
        compositing: CompositingConfig,
    ) -> Self {
        Self {
            config: ray_march,
            shader_params: shader,
            starfield_config: starfield,
            compositing_config: compositing,
            frame_count: 0,
            master_seed: 0,
        }
    }

    pub fn set_master_seed(&mut self, seed: u64) {
        self.master_seed = seed;
    }

    pub fn set_quality(&mut self, quality: &crate::presets::QualityConfig) {
        self.config.max_steps = quality.max_ray_steps;
        self.config.adaptive = quality.adaptive_steps;
    }

    pub fn set_visual_preset(&mut self, preset: &disk_shader::DiskShaderParams) {
        self.shader_params = *preset;
    }
}

impl Default for CpuRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderBackend for CpuRenderer {
    fn render_frame(
        &mut self,
        scene: &Scene,
        camera: &CameraFrame,
        time: f32,
        _rng: &mut dyn rand::RngCore,
        framebuffer: &mut FrameBuffer,
    ) {
        let params = PhysicsParams::new(
            scene.black_hole.mass,
            scene.accretion_disk.inner_radius,
            scene.accretion_disk.outer_radius,
            scene.accretion_disk.rotation_velocity,
        );

        self.starfield_config = (&scene.starfield).into();

        let width = framebuffer.width;
        let height = framebuffer.height;

        for y in 0..height {
            for x in 0..width {
                let ndc_x = (2.0 * (x as f32 + 0.5) / width as f32 - 1.0)
                    * camera.aspect
                    * camera.tan_half_fov;
                let ndc_y = (1.0 - 2.0 * (y as f32 + 0.5) / height as f32) * camera.tan_half_fov;
                let ray = camera.generate_ray(ndc_x, ndc_y);

                let pixel = ray_march::trace_ray(
                    ray,
                    scene,
                    &params,
                    &ray_march::RayMarchConfig {
                        max_steps: self.config.max_steps,
                        adaptive: self.config.adaptive,
                        min_step: self.config.min_step,
                        max_step: self.config.max_step,
                        error_tolerance: self.config.error_tolerance,
                        max_disk_crossings: 3,
                    },
                    &self.shader_params,
                    x,
                    y,
                    time,
                    self.master_seed,
                );

                framebuffer.set(x, y, pixel);
            }
        }

        compositing::post_process(
            framebuffer,
            self.compositing_config.tone_mapping,
            self.compositing_config.vignette_strength,
            self.compositing_config.grain_strength,
            self.frame_count,
            _rng,
        );

        self.frame_count += 1;
    }

    fn present(&mut self, _framebuffer: &FrameBuffer) -> Result<(), crate::error::RenderError> {
        Ok(())
    }

    fn resize(&mut self, _width: u32, _height: u32) {}

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities {
            max_width: 10000,
            max_height: 10000,
            supports_hdr: false,
            supports_compute: false,
            name: "CPU",
        }
    }

    fn name(&self) -> &'static str {
        "CPU Renderer"
    }
}
