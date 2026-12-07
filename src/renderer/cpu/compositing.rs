use crate::renderer::backend::Pixel;

/// Tone mapping operators.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToneMapping {
    None,
    Reinhard,
    #[default]
    Aces,
    AgX,
}

/// Apply tone mapping to a pixel.
pub fn tone_map(pixel: Pixel, method: ToneMapping) -> Pixel {
    match method {
        ToneMapping::None => pixel.clamp(),
        ToneMapping::Reinhard => reinhard(pixel),
        ToneMapping::Aces => aces(pixel),
        ToneMapping::AgX => agx(pixel),
    }
}

/// Reinhard tone mapping: L' = L / (1 + L)
fn reinhard(pixel: Pixel) -> Pixel {
    let l = luminance(pixel);
    if l <= 0.0 {
        return Pixel::BLACK;
    }
    let scale = (l / (1.0 + l)) / l;
    Pixel::new(pixel.r * scale, pixel.g * scale, pixel.b * scale).clamp()
}

/// ACES filmic tone mapping (approximate).
/// From: https://github.com/ampas/ACES
fn aces(pixel: Pixel) -> Pixel {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;

    Pixel::new(
        (pixel.r * (a * pixel.r + b)) / (pixel.r * (c * pixel.r + d) + e),
        (pixel.g * (a * pixel.g + b)) / (pixel.g * (c * pixel.g + d) + e),
        (pixel.b * (a * pixel.b + b)) / (pixel.b * (c * pixel.b + d) + e),
    )
    .clamp()
}

/// AgX tone mapping (simplified).
/// From: https://github.com/sobotka/AgX
fn agx(pixel: Pixel) -> Pixel {
    // Simplified AgX: logistic curve with contrast boost
    let contrast = 1.2;
    let mid = 0.18;

    let agx_channel = |c: f32| -> f32 {
        let x = c / mid;
        let y = 1.0 / (1.0 + (-contrast * (x.ln())).exp());
        y * mid
    };

    Pixel::new(
        agx_channel(pixel.r),
        agx_channel(pixel.g),
        agx_channel(pixel.b),
    )
    .clamp()
}

/// Apply vignette effect.
pub fn apply_vignette(
    pixel: Pixel,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    strength: f32,
) -> Pixel {
    if strength <= 0.0 {
        return pixel;
    }

    let cx = (width as f32 - 1.0) * 0.5;
    let cy = (height as f32 - 1.0) * 0.5;
    let dx = x as f32 - cx;
    let dy = y as f32 - cy;
    let dist = (dx * dx + dy * dy).sqrt();
    let max_dist = (cx * cx + cy * cy).sqrt();
    let vignette = 1.0 - strength * (dist / max_dist).powi(2);

    pixel * vignette.clamp(0.0, 1.0)
}

/// Apply film grain.
pub fn apply_grain(pixel: Pixel, x: u32, y: u32, frame: u32, strength: f32) -> Pixel {
    if strength <= 0.0 {
        return pixel;
    }

    // Deterministic grain from pixel position and frame
    let mut grain_rng = LcgRng::new(((x as u64) << 32) | (y as u64) ^ (frame as u64));
    let grain = (grain_rng.next_f32() - 0.5) * 2.0 * strength;

    Pixel::new(
        (pixel.r + grain).clamp(0.0, 1.0),
        (pixel.g + grain).clamp(0.0, 1.0),
        (pixel.b + grain).clamp(0.0, 1.0),
    )
}

/// Luminance (perceived brightness) using BT.709 weights.
fn luminance(pixel: Pixel) -> f32 {
    0.2126 * pixel.r + 0.7152 * pixel.g + 0.0722 * pixel.b
}

/// Simple LCG RNG for grain.
struct LcgRng {
    state: u64,
}

impl LcgRng {
    fn new(seed: u64) -> Self {
        Self {
            state: seed.wrapping_add(1),
        }
    }

    fn next_f32(&mut self) -> f32 {
        self.state = self
            .state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.state >> 32) as f32 / u32::MAX as f32
    }
}

/// Full post-processing pipeline.
pub fn post_process(
    framebuffer: &mut crate::renderer::backend::FrameBuffer,
    tone_mapping: ToneMapping,
    vignette_strength: f32,
    grain_strength: f32,
    frame: u32,
    _rng: &mut dyn rand::RngCore,
) {
    for y in 0..framebuffer.height {
        for x in 0..framebuffer.width {
            let mut pixel = framebuffer.get(x, y);
            pixel = tone_map(pixel, tone_mapping);
            pixel = apply_vignette(
                pixel,
                x,
                y,
                framebuffer.width,
                framebuffer.height,
                vignette_strength,
            );
            pixel = apply_grain(pixel, x, y, frame, grain_strength);
            framebuffer.set(x, y, pixel);
        }
    }
}
