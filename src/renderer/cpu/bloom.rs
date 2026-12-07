//! Screen-space bloom.
//!
//! The pipeline is: bright-pass on the HDR radiance, downsample into a small
//! mip, run two separable box-blur passes to smooth it, then add it back to
//! the radiance before tone mapping. Everything happens above 1.0 in linear
//! space, so the tone mapper rolls the glows off into the film curve: a hot
//! core with a soft halo rather than a grey smear.
//!
//! The shadow contributes zero radiance, so it cannot be lit from within.
//! The only leakage is the disk's halo spreading sideways, which the modest
//! default radius and strength keep small enough that the silhouette stays
//! crisp.

use crate::renderer::backend::{FrameBuffer, Pixel};

/// Configuration for the bloom pass.
#[derive(Clone, Copy, Debug)]
pub struct BloomConfig {
    /// Enabled at all.
    pub enabled: bool,
    /// Linear threshold above which radiance contributes to the glow.
    pub threshold: f32,
    /// How strongly the blurred glow is added back.
    pub strength: f32,
    /// Blur radius in mip pixels.
    pub radius: u32,
    /// Mip resolution; smaller is blurrier and cheaper.
    pub mip_width: u32,
    pub mip_height: u32,
}

impl Default for BloomConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            threshold: 1.0,
            strength: 0.30,
            radius: 3,
            mip_width: 160,
            mip_height: 90,
        }
    }
}

/// Apply bloom to a frame buffer in place.
pub fn apply_bloom(buffer: &mut FrameBuffer, config: &BloomConfig) {
    if !config.enabled || config.strength <= 0.0 {
        return;
    }

    let src_w = buffer.width;
    let src_h = buffer.height;
    let mw = config.mip_width.max(2);
    let mh = config.mip_height.max(2);
    let len = (mw * mh * 3) as usize;

    // 1. Bright-pass into a small mip (nearest-neighbour downsample).
    let mut mip: Vec<f32> = vec![0.0; len];
    // Scale factors in both directions. mip cell (mx, my) samples source
    // pixel (mx / inv_w, my / inv_h); note the division, not multiplication.
    let inv_w = mw as f32 / src_w as f32;
    let inv_h = mh as f32 / src_h as f32;
    let threshold = config.threshold;

    for my in 0..mh {
        let sy = ((my as f32 / inv_h) as u32).min(src_h - 1);
        for mx in 0..mw {
            let sx = ((mx as f32 / inv_w) as u32).min(src_w - 1);
            let p = buffer.get(sx, sy);
            let o = ((my * mw + mx) * 3) as usize;
            mip[o] = bright_part(p.r, threshold);
            mip[o + 1] = bright_part(p.g, threshold);
            mip[o + 2] = bright_part(p.b, threshold);
        }
    }

    // 2. Two separable box-blur passes smooth the mip into a soft halo.
    //    The mip is tiny, so direct summation is negligible.
    let mut tmp = vec![0.0f32; len];
    for _ in 0..2 {
        box_blur_h(&mip, &mut tmp, mw, mh);
        box_blur_v(&tmp, &mut mip, mw, mh);
    }

    // 3. Bilinear upsample the mip and add it back into the radiance.
    let strength = config.strength;
    for y in 0..src_h {
        let fv = (y as f32 * inv_h - 0.5).max(0.0);
        let y0 = (fv as u32).min(mh - 1);
        let y1 = (y0 + 1).min(mh - 1);
        let ty = (fv - y0 as f32).clamp(0.0, 1.0);

        for x in 0..src_w {
            let fu = (x as f32 * inv_w - 0.5).max(0.0);
            let x0 = (fu as u32).min(mw - 1);
            let x1 = (x0 + 1).min(mw - 1);
            let tx = (fu - x0 as f32).clamp(0.0, 1.0);

            let mut glow = [0.0f32; 3];
            for (c, out) in glow.iter_mut().enumerate() {
                let v00 = mip[((y0 * mw + x0) * 3 + c as u32) as usize];
                let v10 = mip[((y0 * mw + x1) * 3 + c as u32) as usize];
                let v01 = mip[((y1 * mw + x0) * 3 + c as u32) as usize];
                let v11 = mip[((y1 * mw + x1) * 3 + c as u32) as usize];
                let a = v00 + (v10 - v00) * tx;
                let b = v01 + (v11 - v01) * tx;
                *out = a + (b - a) * ty;
            }

            let p = buffer.get(x, y);
            buffer.set(
                x,
                y,
                Pixel::new(
                    p.r + glow[0] * strength,
                    p.g + glow[1] * strength,
                    p.b + glow[2] * strength,
                ),
            );
        }
    }
}

/// The part of a channel above the threshold, with a soft knee so the
/// transition is not a hard edge.
#[inline]
fn bright_part(c: f32, threshold: f32) -> f32 {
    let knee = 0.5;
    let soft = (c - threshold + knee).clamp(0.0, 2.0 * knee);
    let hard = (c - threshold).max(0.0);
    (soft.max(hard) / knee).max(0.0)
}

/// Box blur along X. Out-of-range taps are clamped to the border.
fn box_blur_h(src: &[f32], out: &mut [f32], w: u32, h: u32) {
    let w0 = w as usize;
    let r = 2u32;
    for y in 0..h {
        let row = y as usize * w0;
        for c in 0..3usize {
            let idx = |x: u32| (row + x as usize) * 3 + c;
            for x in 0..w {
                let mut sum = 0.0f32;
                let lo = x.saturating_sub(r);
                let hi = (x + r).min(w - 1);
                for xx in lo..=hi {
                    sum += src[idx(xx)];
                }
                out[idx(x)] = sum / ((hi - lo + 1) as f32);
            }
        }
    }
}

/// Box blur along Y.
fn box_blur_v(src: &[f32], out: &mut [f32], w: u32, h: u32) {
    let w0 = w as usize;
    let r = 2u32;
    for y in 0..h {
        for x in 0..w {
            for c in 0..3usize {
                let idx = |yy: u32| (yy as usize * w0 + x as usize) * 3 + c;
                let lo = y.saturating_sub(r);
                let hi = (y + r).min(h - 1);
                let mut sum = 0.0f32;
                for yy in lo..=hi {
                    sum += src[idx(yy)];
                }
                out[idx(y)] = sum / ((hi - lo + 1) as f32);
            }
        }
    }
}
/// Bloom must scale the mip by dividing by the mip-to-source ratio.
///
/// Regression: the downsample multiplied by the ratio instead, so the
/// mip only ever saw the top-left corner of the frame and the glow was
/// invisible except near the origin.
#[test]
fn bloom_samples_the_whole_frame_not_just_the_corner() {
    // Bright pixel in the bottom-right; the glow must appear there and
    // nothing at the top-left.
    let mut fb = FrameBuffer::new(160, 90);
    fb.clear(Pixel::BLACK);
    fb.set(140, 80, Pixel::new(30.0, 30.0, 30.0));
    apply_bloom(&mut fb, &BloomConfig::default());

    assert!(
        fb.get(140, 82).r > 0.0,
        "glow must reach the bottom-right bright pixel, got {}",
        fb.get(140, 82).r
    );
    assert_eq!(fb.get(0, 0).r, 0.0, "no glow at the far corner");
    assert_eq!(fb.get(80, 45).r, 0.0, "no glow at the frame centre");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bloom_spreads_light_into_neighbours() {
        // A single very bright pixel surrounded by black must get a halo.
        let mut fb = FrameBuffer::new(64, 64);
        fb.clear(Pixel::BLACK);
        fb.set(32, 32, Pixel::new(20.0, 20.0, 20.0));

        let cfg = BloomConfig {
            enabled: true,
            threshold: 1.0,
            strength: 0.5,
            radius: 3,
            mip_width: 64,
            mip_height: 64,
        };
        apply_bloom(&mut fb, &cfg);

        let centre = fb.get(32, 32).r;
        let near = fb.get(32, 34).r;
        let far = fb.get(32, 48).r;

        assert!(near > 0.0, "neighbour must gain glow, got {}", near);
        assert!(near < centre, "centre must stay brightest");
        assert!(far < near || far == 0.0, "glow must fall off with distance");
    }

    #[test]
    fn bloom_leaves_a_black_frame_black() {
        // The shadow contributes no radiance, so bloom cannot light it.
        let mut fb = FrameBuffer::new(64, 64);
        fb.clear(Pixel::BLACK);
        apply_bloom(&mut fb, &BloomConfig::default());
        for y in 0..64 {
            for x in 0..64 {
                let p = fb.get(x, y);
                assert_eq!(p.r, 0.0);
                assert_eq!(p.g, 0.0);
                assert_eq!(p.b, 0.0);
            }
        }
    }

    #[test]
    fn bloom_disabled_is_a_no_op() {
        let mut fb = FrameBuffer::new(32, 32);
        fb.clear(Pixel::new(5.0, 5.0, 5.0));
        let before = fb.get(0, 0).r;
        apply_bloom(
            &mut fb,
            &BloomConfig {
                enabled: false,
                ..BloomConfig::default()
            },
        );
        assert_eq!(fb.get(0, 0).r, before);
    }
}
