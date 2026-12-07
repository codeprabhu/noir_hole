pub mod capabilities;
pub mod display;

use crate::camera::CameraFrame;
use crate::renderer::backend::{BackendCapabilities, FrameBuffer, RenderBackend};
use crate::renderer::terminal::capabilities::TerminalCapabilities;
use crate::renderer::terminal::display::draw_framebuffer;
use crate::scene::Scene;
use crossterm::{
    cursor::{Hide, Show},
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use std::io::{BufWriter, Write};

/// Terminal backend using crossterm and half-block compositing.
pub struct TerminalBackend {
    writer: BufWriter<std::io::Stdout>,
    capabilities: TerminalCapabilities,
    frame_count: u32,
    master_seed: u64,
}

impl TerminalBackend {
    pub fn new() -> Result<Self, crate::error::TerminalError> {
        let mut stdout = BufWriter::new(std::io::stdout());

        // Setup terminal
        execute!(
            stdout,
            EnterAlternateScreen,
            EnableMouseCapture,
            Hide,
            Clear(ClearType::All)
        )?;

        terminal::enable_raw_mode()?;

        Ok(Self {
            writer: stdout,
            capabilities: TerminalCapabilities::detect(),
            frame_count: 0,
            master_seed: 0,
        })
    }

    pub fn set_master_seed(&mut self, seed: u64) {
        self.master_seed = seed;
    }

    pub fn capabilities(&self) -> &TerminalCapabilities {
        &self.capabilities
    }
}

impl RenderBackend for TerminalBackend {
    fn render_frame(
        &mut self,
        scene: &Scene,
        camera: &CameraFrame,
        time: f32,
        _rng: &mut dyn rand::RngCore,
        framebuffer: &mut FrameBuffer,
    ) {
        let params = crate::physics::PhysicsParams::new(
            scene.black_hole.mass,
            scene.accretion_disk.inner_radius,
            scene.accretion_disk.outer_radius,
            scene.accretion_disk.rotation_velocity,
        );

        let width = framebuffer.width;
        let height = framebuffer.height;

        for y in 0..height {
            for x in 0..width {
                let ndc_x = (2.0 * (x as f32 + 0.5) / width as f32 - 1.0)
                    * camera.aspect
                    * camera.tan_half_fov;
                let ndc_y = (1.0 - 2.0 * (y as f32 + 0.5) / height as f32) * camera.tan_half_fov;
                let ray = camera.generate_ray(ndc_x, ndc_y);

                // Use default shader params for terminal (Interstellar-like)
                let shader_params = crate::renderer::cpu::disk_shader::DiskShaderParams {
                    temperature_profile:
                        crate::renderer::cpu::disk_shader::TemperatureProfile::ShakuraSunyaev,
                    emissivity_profile:
                        crate::renderer::cpu::disk_shader::EmissivityProfile::PowerLaw {
                            exponent: -2.0,
                        },
                    doppler_factor: 1.0,
                    redshift_factor: 0.8,
                    beaming_factor: 1.2,
                    turbulence_strength: 0.15,
                    spiral_strength: 0.08,
                };

                let pixel = crate::renderer::cpu::ray_march::trace_ray(
                    ray,
                    scene,
                    &params,
                    &crate::renderer::cpu::ray_march::RayMarchConfig {
                        max_steps: 256,
                        adaptive: true,
                        min_step: 0.01,
                        max_step: 0.5,
                        error_tolerance: 1e-3,
                        max_disk_crossings: 3,
                    },
                    &shader_params,
                    x,
                    y,
                    time,
                    self.master_seed,
                );

                framebuffer.set(x, y, pixel);
            }
        }

        // Post-processing
        crate::renderer::cpu::compositing::post_process(
            framebuffer,
            crate::renderer::cpu::compositing::ToneMapping::Aces,
            0.3,
            0.0,
            self.frame_count,
            _rng,
        );

        self.frame_count += 1;
    }

    fn present(&mut self, framebuffer: &FrameBuffer) -> Result<(), crate::error::RenderError> {
        let (term_width, term_height) = terminal::size()?;
        let status = " BLACK HOLE | drag: orbit | +/- or wheel: zoom | q/Esc: quit ";

        draw_framebuffer(
            &mut self.writer,
            framebuffer,
            term_width,
            term_height,
            status,
        )?;
        Ok(())
    }

    fn resize(&mut self, _width: u32, _height: u32) {
        // Terminal size is handled by crossterm::terminal::size() at present time
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities {
            max_width: 1000,
            max_height: 500,
            supports_hdr: false,
            supports_compute: false,
            name: "Terminal",
        }
    }

    fn name(&self) -> &'static str {
        "Terminal (crossterm)"
    }
}

impl Drop for TerminalBackend {
    fn drop(&mut self) {
        let _ = execute!(
            self.writer,
            Show,
            DisableMouseCapture,
            crossterm::style::ResetColor,
            LeaveAlternateScreen
        );
        let _ = terminal::disable_raw_mode();
        let _ = self.writer.flush();
    }
}
