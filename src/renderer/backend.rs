use crate::camera::CameraFrame;
use crate::scene::Scene;

/// Linear RGB pixel in [0, 1] range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pixel {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl Pixel {
    pub const BLACK: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
    };
    pub const WHITE: Self = Self {
        r: 1.0,
        g: 1.0,
        b: 1.0,
    };

    pub const fn new(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }

    pub fn clamp(self) -> Self {
        Self::new(
            self.r.clamp(0.0, 1.0),
            self.g.clamp(0.0, 1.0),
            self.b.clamp(0.0, 1.0),
        )
    }

    /// Convert to sRGB u8 for display (applies OETF).
    pub fn to_srgb_u8(self) -> [u8; 3] {
        fn oetf(c: f32) -> f32 {
            if c <= 0.0031308 {
                12.92 * c
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            }
        }
        let c = self.clamp();
        [
            (oetf(c.r) * 255.0).round() as u8,
            (oetf(c.g) * 255.0).round() as u8,
            (oetf(c.b) * 255.0).round() as u8,
        ]
    }
}

impl std::ops::Add for Pixel {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(self.r + rhs.r, self.g + rhs.g, self.b + rhs.b)
    }
}

impl std::ops::AddAssign for Pixel {
    fn add_assign(&mut self, rhs: Self) {
        self.r += rhs.r;
        self.g += rhs.g;
        self.b += rhs.b;
    }
}

impl std::ops::Mul<f32> for Pixel {
    type Output = Self;
    fn mul(self, rhs: f32) -> Self {
        Self::new(self.r * rhs, self.g * rhs, self.b * rhs)
    }
}

/// Contiguous pixel buffer (row-major: y * width + x).
#[derive(Clone, Debug)]
pub struct FrameBuffer {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<Pixel>,
}

impl FrameBuffer {
    pub fn new(width: u32, height: u32) -> Self {
        assert!(
            width > 0 && height > 0,
            "FrameBuffer dimensions must be positive"
        );
        Self {
            width,
            height,
            pixels: vec![Pixel::BLACK; (width * height) as usize],
        }
    }

    pub fn get(&self, x: u32, y: u32) -> Pixel {
        assert!(x < self.width && y < self.height);
        self.pixels[(y * self.width + x) as usize]
    }

    pub fn set(&mut self, x: u32, y: u32, pixel: Pixel) {
        assert!(x < self.width && y < self.height);
        self.pixels[(y * self.width + x) as usize] = pixel;
    }

    pub fn clear(&mut self, color: Pixel) {
        self.pixels.fill(color);
    }
}

/// Capabilities of a render backend.
#[derive(Clone, Copy, Debug)]
pub struct BackendCapabilities {
    pub max_width: u32,
    pub max_height: u32,
    pub supports_hdr: bool,
    pub supports_compute: bool,
    pub name: &'static str,
}

/// Trait for rendering backends.
pub trait RenderBackend: Send + Sync {
    /// Render a frame into the provided buffer.
    fn render_frame(
        &mut self,
        scene: &Scene,
        camera: &CameraFrame,
        time: f32,
        rng: &mut dyn rand::RngCore,
        framebuffer: &mut FrameBuffer,
    );

    /// Present the framebuffer to the output device.
    fn present(&mut self, framebuffer: &FrameBuffer) -> Result<(), crate::error::RenderError>;

    /// Resize the backend's internal resources.
    fn resize(&mut self, width: u32, height: u32);

    /// Get backend capabilities.
    fn capabilities(&self) -> BackendCapabilities;

    /// Backend name for debugging.
    fn name(&self) -> &'static str;

    /// Set the master seed for deterministic rendering.
    fn set_master_seed(&mut self, seed: u64) {
        // Default implementation does nothing
        let _ = seed;
    }
}
