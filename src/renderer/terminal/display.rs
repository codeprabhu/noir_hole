use crate::renderer::backend::{FrameBuffer, Pixel};
use crossterm::style::Color;

/// Draw a framebuffer using terminal half-blocks at native resolution.
///
/// The framebuffer is expected to be exactly `term_width` x `2 * term_height`
/// columns: one framebuffer column per terminal column, and two framebuffer
/// rows per terminal row, because a cell's upper and lower half are two
/// independent subpixels. The previous path rendered at twice that in both
/// directions and then averaged a 2x2 block down to one cell, which discarded
/// three quarters of the rays it had traced and is why the terminal image
/// looked soft.
///
/// No thresholding or averaging is applied here. Each half-block's colour is
/// the colour of the ray that hit it, so the terminal shows exactly the
/// resolution it is being given.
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

    let cols = (framebuffer.width as u16).min(term_width);
    // Two subpixel-rows per terminal row; reserve the last row for status.
    let subpixel_rows = framebuffer.height as u16;
    let rows = (subpixel_rows / 2).min(term_height.saturating_sub(1));

    let mut last_fg = Color::Rgb { r: 0, g: 0, b: 0 };
    let mut last_bg = Color::Rgb { r: 0, g: 0, b: 0 };

    for row in 0..rows {
        queue!(stdout, MoveTo(0, row))?;

        for col in 0..cols {
            // Upper half-block and lower half-block.
            let top = framebuffer.get(col as u32, (row * 2) as u32);
            let bottom = framebuffer.get(col as u32, (row * 2 + 1) as u32);

            let fg = to_color(top);
            let bg = to_color(bottom);

            // Only emit colour escapes when they change; a 100x30 frame is
            // 3000 cells and most of them share a neighbour's colour.
            if col == 0 || fg != last_fg {
                queue!(stdout, SetForegroundColor(fg))?;
                last_fg = fg;
            }
            if col == 0 || bg != last_bg {
                queue!(stdout, SetBackgroundColor(bg))?;
                last_bg = bg;
            }

            // ▀ paints the top half in the foreground colour and leaves the
            // bottom half in the background colour, which is exactly the split
            // this framebuffer encodes.
            queue!(stdout, Print('\u{2580}'))?;
        }
    }

    queue!(
        stdout,
        ResetColor,
        MoveTo(0, term_height.saturating_sub(1)),
        Print(status)
    )?;

    stdout.flush()
}

/// Convert a linear-RGB pixel to sRGB for the terminal.
#[inline]
fn to_color(pixel: Pixel) -> Color {
    let [r, g, b] = pixel.to_srgb_u8();
    Color::Rgb { r, g, b }
}
