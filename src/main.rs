use clap::Parser;
use noir_hole::{Config, render::render_to_png, run};

fn main() -> std::process::ExitCode {
    let cli = noir_hole::config::Cli::parse();

    match cli.command {
        Some(noir_hole::config::Commands::Run) | None => {
            // Interactive run mode (default)
            let config = match Config::load() {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("Configuration error: {}", e);
                    return std::process::ExitCode::FAILURE;
                }
            };

            if let Err(e) = run(config) {
                eprintln!("Runtime error: {}", e);
                return std::process::ExitCode::FAILURE;
            }
        }
        Some(noir_hole::config::Commands::Render { .. }) => {
            // Offline render mode
            let (config, render_config) = match Config::load_render_config() {
                Ok((c, rc)) => (c, rc),
                Err(e) => {
                    eprintln!("Configuration error: {}", e);
                    return std::process::ExitCode::FAILURE;
                }
            };

            if let Err(e) = render_to_png(config, render_config) {
                eprintln!("Render error: {}", e);
                return std::process::ExitCode::FAILURE;
            }
        }
    }

    std::process::ExitCode::SUCCESS
}
