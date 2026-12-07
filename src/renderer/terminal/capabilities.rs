use std::env;

/// Detected terminal capabilities.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalCapabilities {
    pub truecolor: bool,
    pub kitty_graphics: bool,
    pub sixel: bool,
    pub unicode: bool,
    pub mouse_tracking: bool,
    pub alternate_screen: bool,
}

impl TerminalCapabilities {
    pub fn detect() -> Self {
        let term = env::var("TERM").unwrap_or_default();
        let colorterm = env::var("COLORTERM").unwrap_or_default();
        let kitty_window = env::var("KITTY_WINDOW_ID").is_ok();

        // Truecolor support
        let truecolor = colorterm.contains("truecolor")
            || colorterm.contains("24bit")
            || term.contains("xterm-256color")
            || term.contains("alacritty")
            || term.contains("kitty")
            || term.contains("wezterm")
            || term.contains("foot")
            || term.contains("konsole");

        // Kitty graphics protocol
        let kitty_graphics = kitty_window || term == "kitty";

        // Sixel support (conservative detection)
        let sixel = term.contains("sixel")
            || term.contains("mlterm")
            || env::var("TERM_PROGRAM").unwrap_or_default() == "iTerm2";

        // Unicode support (most modern terminals)
        let unicode = true; // Assume UTF-8

        // Mouse tracking (most terminals with crossterm support)
        let mouse_tracking = true;

        // Alternate screen
        let alternate_screen = true;

        Self {
            truecolor,
            kitty_graphics,
            sixel,
            unicode,
            mouse_tracking,
            alternate_screen,
        }
    }

    pub fn best_graphics_backend(&self) -> GraphicsBackend {
        if self.kitty_graphics {
            GraphicsBackend::Kitty
        } else if self.sixel {
            GraphicsBackend::Sixel
        } else {
            GraphicsBackend::Cpu
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GraphicsBackend {
    #[default]
    Auto,
    Cpu,
    Kitty,
    Sixel,
    Wgpu,
}
