pub mod bloom;
pub mod compositing;
pub mod disk_shader;
pub mod ray_march;
pub mod starfield;

use crate::camera::CameraFrame;
use crate::physics::PhysicsParams;
use crate::renderer::backend::{BackendCapabilities, FrameBuffer, RenderBackend};
use crate::scene::Scene;

/// CPU-based renderer.
///
/// The frame is traced in parallel with rayon by row, which is embarrassingly
/// parallel because every ray is independent and the procedural generation is
/// seeded from (x, y, master_seed) rather than from shared RNG state.
pub struct CpuRenderer {
    config: ray_march::RayMarchConfig,
    shader_params: disk_shader::DiskShaderParams,
    compositing_config: CompositingConfig,
    bloom_config: bloom::BloomConfig,
    frame_count: u32,
    master_seed: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct CompositingConfig {
    pub tone_mapping: compositing::ToneMapping,
    pub vignette_strength: f32,
    pub grain_strength: f32,
    pub exposure: f32,
}

impl Default for CompositingConfig {
    fn default() -> Self {
        Self {
            tone_mapping: compositing::ToneMapping::Aces,
            vignette_strength: 0.25,
            grain_strength: 0.0,
            exposure: 1.0,
        }
    }
}

impl CpuRenderer {
    pub fn new() -> Self {
        Self {
            config: ray_march::RayMarchConfig::default(),
            shader_params: disk_shader::DiskShaderParams::default(),
            compositing_config: CompositingConfig::default(),
            bloom_config: bloom::BloomConfig::default(),
            frame_count: 0,
            master_seed: 0,
        }
    }

    pub fn with_config(
        ray_march: ray_march::RayMarchConfig,
        shader: disk_shader::DiskShaderParams,
        compositing: CompositingConfig,
    ) -> Self {
        Self {
            config: ray_march,
            shader_params: shader,
            compositing_config: compositing,
            bloom_config: bloom::BloomConfig::default(),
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
        self.config.max_dphi = quality.max_dphi;
        self.config.max_dr = quality.max_dr;
    }

    pub fn set_visual_preset(&mut self, preset: &disk_shader::DiskShaderParams) {
        self.shader_params = *preset;
    }

    pub fn set_compositing(&mut self, compositing: CompositingConfig) {
        self.compositing_config = compositing;
    }

    pub fn set_bloom(&mut self, bloom: bloom::BloomConfig) {
        self.bloom_config = bloom;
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
        rng: &mut dyn rand::RngCore,
        framebuffer: &mut FrameBuffer,
    ) {
        let params = PhysicsParams::new(
            scene.black_hole.mass,
            scene.accretion_disk.inner_radius,
            scene.accretion_disk.outer_radius,
            scene.accretion_disk.rotation_velocity,
        );

        let width = framebuffer.width;
        let height = framebuffer.height;
        let config = self.config;
        let shader_params = self.shader_params;
        let compositing = self.compositing_config;
        let master_seed = self.master_seed;
        let frame = self.frame_count;
        let _ = rng;

        // Trace all rows in parallel. Each row produces its own pixel data,
        // which is then written back at its offset.
        use rayon::prelude::*;

        let rows: Vec<Vec<crate::renderer::backend::Pixel>> = (0..height)
            .into_par_iter()
            .map(|y| {
                let mut row = Vec::with_capacity(width as usize);
                for x in 0..width {
                    let ndc_x = (2.0 * (x as f32 + 0.5) / width as f32 - 1.0)
                        * camera.aspect
                        * camera.tan_half_fov;
                    let ndc_y =
                        (1.0 - 2.0 * (y as f32 + 0.5) / height as f32) * camera.tan_half_fov;
                    let ray = camera.generate_ray(ndc_x, ndc_y);

                    // Trace in HDR. Tone mapping happens after bloom, so
                    // the glow has values above 1.0 to work with.
                    let pixel = ray_march::trace_ray(
                        ray,
                        scene,
                        &params,
                        &config,
                        &shader_params,
                        x,
                        y,
                        time,
                        master_seed,
                    );
                    row.push(pixel);
                }
                row
            })
            .collect();

        for (y, row) in rows.into_iter().enumerate() {
            for (x, pixel) in row.into_iter().enumerate() {
                framebuffer.set(x as u32, y as u32, pixel);
            }
        }

        // Bloom on the assembled HDR radiance, in parallel over rows.
        bloom::apply_bloom(framebuffer, &self.bloom_config);

        // Tone map, vignette, grain: per-pixel, parallel.
        let pp_rows: Vec<Vec<crate::renderer::backend::Pixel>> = (0..height)
            .into_par_iter()
            .map(|y| {
                let mut row = Vec::with_capacity(width as usize);
                for x in 0..width {
                    let mut pixel = framebuffer.get(x, y);
                    compositing::post_process_pixel(
                        &mut pixel,
                        x,
                        y,
                        width,
                        height,
                        compositing.exposure,
                        compositing.tone_mapping,
                        compositing.vignette_strength,
                        compositing.grain_strength,
                        frame,
                    );
                    row.push(pixel);
                }
                row
            })
            .collect();

        for (y, row) in pp_rows.into_iter().enumerate() {
            for (x, pixel) in row.into_iter().enumerate() {
                framebuffer.set(x as u32, y as u32, pixel);
            }
        }

        self.frame_count = self.frame_count.wrapping_add(1);
    }

    fn present(&mut self, _framebuffer: &FrameBuffer) -> Result<(), crate::error::RenderError> {
        Ok(())
    }

    fn resize(&mut self, _width: u32, _height: u32) {}

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities {
            max_width: 8192,
            max_height: 8192,
            supports_hdr: false,
            supports_compute: false,
            name: "CPU (rayon)",
        }
    }

    fn name(&self) -> &'static str {
        "CPU Renderer (rayon)"
    }
}
