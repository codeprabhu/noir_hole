use crate::renderer::backend::{FrameBuffer, Pixel};
use crossterm::style::Color;

/// Half-block characters for 2x2 compositing.
const HALF_BLOCKS: [char; 16] = [
    ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
];

/// Encode a 2x2 pixel block into a half-block character with foreground/background colors.
pub fn encode_cell(pixels: [Pixel; 4]) -> (char, Color, Color) {
    // Convert to luminance
    let luminance = pixels.map(|p| 0.2126 * p.r + 0.7152 * p.g + 0.0722 * p.b);

    // Threshold at average luminance (minimum 0.03)
    let avg = (luminance[0] + luminance[1] + luminance[2] + luminance[3]) / 4.0;
    let threshold = avg.max(0.03);

    // Build 4-bit mask
    let mut mask = 0u8;
    for (i, &lum) in luminance.iter().enumerate() {
        if lum >= threshold {
            mask |= 1 << i;
        }
    }

    // Average foreground (lit) and background (unlit) colors
    let mut fg_r = 0.0f32;
    let mut fg_g = 0.0f32;
    let mut fg_b = 0.0f32;
    let mut bg_r = 0.0f32;
    let mut bg_g = 0.0f32;
    let mut bg_b = 0.0f32;
    let mut fg_count = 0u32;
    let mut bg_count = 0u32;

    for (i, pixel) in pixels.iter().enumerate() {
        if mask & (1 << i) != 0 {
            fg_r += pixel.r;
            fg_g += pixel.g;
            fg_b += pixel.b;
            fg_count += 1;
        } else {
            bg_r += pixel.r;
            bg_g += pixel.g;
            bg_b += pixel.b;
            bg_count += 1;
        }
    }

    let fg = if fg_count > 0 {
        Color::Rgb {
            r: ((fg_r / fg_count as f32) * 255.0) as u8,
            g: ((fg_g / fg_count as f32) * 255.0) as u8,
            b: ((fg_b / fg_count as f32) * 255.0) as u8,
        }
    } else {
        Color::Rgb { r: 0, g: 0, b: 0 }
    };

    let bg = if bg_count > 0 {
        Color::Rgb {
            r: ((bg_r / bg_count as f32) * 255.0) as u8,
            g: ((bg_g / bg_count as f32) * 255.0) as u8,
            b: ((bg_b / bg_count as f32) * 255.0) as u8,
        }
    } else {
        Color::Rgb { r: 0, g: 0, b: 0 }
    };

    (HALF_BLOCKS[mask as usize], fg, bg)
}

/// Draw a framebuffer to terminal using half-block compositing.
pub fn draw_framebuffer<W: std::io::Write>(
    stdout: &mut W,
    framebuffer: &FrameBuffer,
    term_width: u16,
    term_height: u16,
    status: &str,
) -> std::io::Result<()> {
    use crossterm::{
        cursor::MoveTo,
        queue,
        style::{Print, ResetColor, SetBackgroundColor, SetForegroundColor},
    };

    let rendered_rows = (framebuffer.height / 2).min(term_height.saturating_sub(1) as u32);
    let draw_width = (framebuffer.width / 2).min(term_width as u32);

    for row in 0..rendered_rows {
        queue!(stdout, MoveTo(0, row as u16))?;

        for cell_x in 0..draw_width {
            let x = cell_x * 2;
            let y = row * 2;

            let samples = [
                framebuffer.get(x, y),
                framebuffer.get(x + 1, y),
                framebuffer.get(x, y + 1),
                framebuffer.get(x + 1, y + 1),
            ];

            let (glyph, fg, bg) = encode_cell(samples);

            queue!(
                stdout,
                SetForegroundColor(fg),
                SetBackgroundColor(bg),
                Print(glyph)
            )?;
        }
    }

    // Status line
    queue!(
        stdout,
        ResetColor,
        MoveTo(0, term_height.saturating_sub(1)),
        Print(status)
    )?;

    stdout.flush()
}
