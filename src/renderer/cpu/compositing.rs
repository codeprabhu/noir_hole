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
///
/// Tone mapping is applied to the brightest channel and the result is used to
/// scale all three. Mapping the channels independently compresses them all
/// into a narrow band once the radiance is well above 1, which is what turns
/// a hot disk into a flat white one; scaling preserves the hue so a 3200 K
/// disk stays orange all the way to the highlights.
pub fn tone_map(pixel: Pixel, method: ToneMapping) -> Pixel {
    let max_channel = pixel.r.max(pixel.g).max(pixel.b);
    if !max_channel.is_finite() || max_channel <= 0.0 {
        return Pixel::BLACK;
    }
    let mapped = match method {
        ToneMapping::None => reinhard_scalar(max_channel),
        ToneMapping::Reinhard => reinhard_scalar(max_channel),
        ToneMapping::Aces => aces_scalar(max_channel),
        ToneMapping::AgX => agx_scalar(max_channel),
    };
    pixel * (mapped / max_channel)
}

/// ACES filmic approximation (Stephen Hill's fit) for a single value.
fn aces_scalar(v: f32) -> f32 {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    (v * (a * v + b)) / (v * (c * v + d) + e)
}

/// Extended Reinhard: L' = L(1+L/W²)/(1+L), with white at 4.
fn reinhard_scalar(v: f32) -> f32 {
    let white = 4.0;
    (v * (1.0 + v / (white * white))) / (1.0 + v)
}

/// AgX-style: log-ish curve that holds highlight detail well.
fn agx_scalar(v: f32) -> f32 {
    let v = v.max(0.0);
    let s = 1.0 / (1.0 + v * v);
    (v * s + (1.0 - s) * 0.9).clamp(0.0, 1.0)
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
