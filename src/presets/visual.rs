use crate::renderer::cpu::disk_shader::DiskShaderParams;
use crate::renderer::cpu::disk_shader::presets as disk_presets;

/// Get disk shader parameters for a visual preset.
///
/// The presets differ mainly in how far the physical model is pushed toward
/// the cinematic look versus a neutral, interpretable rendering. All of them
/// share the same physics (Shakura-Sunyaev temperature, Keplerian rotation,
/// gravitational redshift and relativistic beaming); only the artistic gains
/// differ.
pub fn visual_preset(preset: crate::config::VisualPreset) -> DiskShaderParams {
    match preset {
        crate::config::VisualPreset::Default => disk_presets::default_preset(),
        crate::config::VisualPreset::Interstellar => disk_presets::interstellar_preset(),
        crate::config::VisualPreset::Scientific => disk_presets::scientific_preset(),
        crate::config::VisualPreset::HighContrast => disk_presets::high_contrast_preset(),
    }
}
