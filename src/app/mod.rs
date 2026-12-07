mod input;
mod runtime;

use crate::app::input::{Action, InputState};
use crate::camera::Camera;
use crate::config::Config;
use crate::error::AppError;
use crate::renderer::{FrameBuffer, RenderBackend, TerminalBackend};
use crate::rng::RngStreams;
use crate::scene::Scene;
use crossterm::{event, terminal};
use std::time::{Duration, Instant};

pub fn run(config: Config) -> Result<(), AppError> {
    // Initialize scene
    let scene = Scene::from_config(&config);
    scene.validate()?;

    // Initialize camera
    let mut camera = Camera::new(&config.camera);

    // Initialize renderer backend
    let mut backend: Box<dyn RenderBackend> = match config.graphics_backend {
        crate::config::GraphicsBackend::Auto => {
            let caps = crate::renderer::terminal::capabilities::TerminalCapabilities::detect();
            match caps.best_graphics_backend() {
                crate::renderer::terminal::capabilities::GraphicsBackend::Cpu => {
                    Box::new(TerminalBackend::new()?)
                }
                _ => Box::new(TerminalBackend::new()?), // Fallback to CPU terminal
            }
        }
        crate::config::GraphicsBackend::Cpu => Box::new(TerminalBackend::new()?),
        _ => Box::new(TerminalBackend::new()?), // Fallback
    };

    // Set master seed on the backend for deterministic rendering
    backend.set_master_seed(config.seed);

    // Setup signal handling
    runtime::setup_signal_handlers();

    // Main loop
    let mut input_state = InputState::default();
    let mut rng_streams = RngStreams::new(config.seed);
    let start_time = Instant::now();
    let frame_duration = Duration::from_millis(1000 / config.target_fps as u64);

    loop {
        if runtime::is_shutdown_requested() {
            break;
        }

        let frame_start = Instant::now();

        // Handle input
        while event::poll(Duration::ZERO)? {
            let event = event::read()?;
            if let Some(action) = input_state.handle(event) {
                match action {
                    Action::Quit => return Ok(()),
                    Action::Orbit { dx, dy } => camera.orbit(dx, dy),
                    Action::Zoom(amount) => camera.zoom(amount),
                    Action::ToggleDebug => { /* TODO */ }
                    Action::Screenshot => { /* TODO */ }
                }
            }
        }

        // Get terminal size
        let (term_width, term_height) = terminal::size()?;
        if term_width == 0 || term_height < 2 {
            std::thread::sleep(Duration::from_millis(33));
            continue;
        }

        // Render dimensions: 2 subpixels per terminal cell
        let width = term_width as u32 * 2;
        let height = (term_height.saturating_sub(1) as u32) * 2;

        // Create framebuffer
        let mut framebuffer = FrameBuffer::new(width, height);

        // Camera frame
        let camera_frame = camera.frame(width, height);

        // Time for animation
        let time = start_time.elapsed().as_secs_f32();

        // Render frame - use master RNG stream for general rendering
        backend.render_frame(
            &scene,
            &camera_frame,
            time,
            rng_streams.master(),
            &mut framebuffer,
        );

        // Present frame
        backend.present(&framebuffer)?;

        // Frame timing
        let elapsed = frame_start.elapsed();
        if elapsed < frame_duration {
            std::thread::sleep(frame_duration - elapsed);
        }
    }

    Ok(())
}
