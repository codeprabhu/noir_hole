use crate::renderer::cpu::disk_shader::DiskShaderParams;

/// Get disk shader parameters for a visual preset.
pub fn visual_preset(preset: crate::config::VisualPreset) -> DiskShaderParams {
    match preset {
        crate::config::VisualPreset::Default => DiskShaderParams::default(),
        crate::config::VisualPreset::Interstellar => DiskShaderParams {
            temperature_profile:
                crate::renderer::cpu::disk_shader::TemperatureProfile::ShakuraSunyaev,
            emissivity_profile: crate::renderer::cpu::disk_shader::EmissivityProfile::PowerLaw {
                exponent: -2.0,
            },
            doppler_factor: 1.0,
            redshift_factor: 0.8,
            beaming_factor: 1.2,
            turbulence_strength: 0.15,
            spiral_strength: 0.08,
        },
        crate::config::VisualPreset::Scientific => DiskShaderParams {
            temperature_profile:
                crate::renderer::cpu::disk_shader::TemperatureProfile::ShakuraSunyaev,
            emissivity_profile: crate::renderer::cpu::disk_shader::EmissivityProfile::PowerLaw {
                exponent: -2.0,
            },
            doppler_factor: 1.0,
            redshift_factor: 1.0,
            beaming_factor: 1.0,
            turbulence_strength: 0.0,
            spiral_strength: 0.0,
        },
        crate::config::VisualPreset::HighContrast => DiskShaderParams {
            temperature_profile:
                crate::renderer::cpu::disk_shader::TemperatureProfile::ShakuraSunyaev,
            emissivity_profile: crate::renderer::cpu::disk_shader::EmissivityProfile::PowerLaw {
                exponent: -2.0,
            },
            doppler_factor: 1.0,
            redshift_factor: 1.0,
            beaming_factor: 1.5,
            turbulence_strength: 0.0,
            spiral_strength: 0.0,
        },
    }
}
