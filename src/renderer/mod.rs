pub mod backend;
pub mod cpu;
pub mod terminal;

pub use backend::{BackendCapabilities, FrameBuffer, Pixel, RenderBackend};
pub use cpu::CpuRenderer;
pub use terminal::TerminalBackend;
