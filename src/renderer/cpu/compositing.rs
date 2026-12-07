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
        ToneMapping::None => reinhard(pixel),
        ToneMapping::Reinhard => reinhard(pixel),
        ToneMapping::Aces => aces(pixel),
        ToneMapping::AgX => agx(pixel),
    }
}

/// ACES filmic approximation (Stephen Hill's fit).
///
/// This is the standard Narkowicz fit, applied per channel in linear light.
/// Handles HDR input (values well above 1) without clipping.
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

/// Extended Reinhard: L' = L(1+L/W²)/(1+L).
fn reinhard(pixel: Pixel) -> Pixel {
    let white = 4.0;
    let map = |c: f32| (c * (1.0 + c / (white * white))) / (1.0 + c);
    Pixel::new(map(pixel.r), map(pixel.g), map(pixel.b)).clamp()
}

/// AgX-style: log-ish curve that holds highlight detail well.
fn agx(pixel: Pixel) -> Pixel {
    // Log-lin hybrid: compress highlights before mapping.
    let map = |c: f32| {
        let v = c.max(0.0);
        // Soft shoulder
        let s = 1.0 / (1.0 + v * v);
        (v * s + (1.0 - s) * 0.9).clamp(0.0, 1.0)
    };
    Pixel::new(map(pixel.r), map(pixel.g), map(pixel.b)).clamp()
}

/// Apply vignette to a pixel.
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
    let dx = (x as f32 - cx) / cx.max(1.0);
    let dy = (y as f32 - cy) / cy.max(1.0);
    // r² normalized to 1 at the corner
    let r2 = dx * dx + dy * dy;
    let vignette = 1.0 - strength * r2;
    pixel * vignette.clamp(0.0, 1.0)
}

/// Apply deterministic film grain to a pixel.
pub fn apply_grain(pixel: Pixel, x: u32, y: u32, frame: u32, strength: f32) -> Pixel {
    if strength <= 0.0 {
        return pixel;
    }

    let mut rng = crate::rng::LcgRng::new(((x as u64) << 32) | (y as u64) ^ (frame as u64));
    let n = rng.next_f32() - 0.5;

    Pixel::new(
        (pixel.r + n * strength).clamp(0.0, 1.0),
        (pixel.g + n * strength).clamp(0.0, 1.0),
        (pixel.b + n * strength).clamp(0.0, 1.0),
    )
}

/// Full per-pixel post-processing: exposure → tone map → vignette → grain.
///
/// Kept as a single function so the parallel row loop can apply it without
/// re-entering the whole frame buffer.
#[allow(clippy::too_many_arguments)]
pub fn post_process_pixel(
    pixel: &mut Pixel,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    exposure: f32,
    tone_mapping: ToneMapping,
    vignette_strength: f32,
    grain_strength: f32,
    frame: u32,
) {
    // Exposure is applied in linear space, before tone mapping.
    let exposed = Pixel::new(pixel.r * exposure, pixel.g * exposure, pixel.b * exposure);
    let mapped = tone_map(exposed, tone_mapping);
    let vignetted = apply_vignette(mapped, x, y, width, height, vignette_strength);
    *pixel = apply_grain(vignetted, x, y, frame, grain_strength);
}

/// Full post-processing pipeline over a whole frame buffer.
pub fn post_process(
    framebuffer: &mut crate::renderer::backend::FrameBuffer,
    tone_mapping: ToneMapping,
    vignette_strength: f32,
    grain_strength: f32,
    frame: u32,
    exposure: f32,
    _rng: &mut dyn rand::RngCore,
) {
    let width = framebuffer.width;
    let height = framebuffer.height;
    for y in 0..height {
        for x in 0..width {
            let mut pixel = framebuffer.get(x, y);
            post_process_pixel(
                &mut pixel,
                x,
                y,
                width,
                height,
                exposure,
                tone_mapping,
                vignette_strength,
                grain_strength,
                frame,
            );
            framebuffer.set(x, y, pixel);
        }
    }
}
