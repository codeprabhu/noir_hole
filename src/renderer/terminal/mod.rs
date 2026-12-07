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
        // The terminal does not reimplement the physics or the shading: it
        // delegates to the shared CPU renderer, which is the same code path
        // used for offline image output. Only the presentation differs.
        let mut cpu = crate::renderer::cpu::CpuRenderer::new();
        cpu.set_master_seed(self.master_seed);
        cpu.set_quality(&crate::presets::QualityConfig::from_preset(
            crate::config::QualityPreset::Medium,
        ));
        cpu.set_visual_preset(&crate::renderer::cpu::disk_shader::presets::interstellar_preset());

        cpu.render_frame(scene, camera, time, _rng, framebuffer);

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
        // Terminal size is queried from crossterm at present time.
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
