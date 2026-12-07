use crate::math::Vec3;
use crate::physics::PhysicsParams;
use crate::renderer::backend::Pixel;
use crate::scene::AccretionDisk;

/// Parameters controlling disk shading.
#[derive(Clone, Copy, Debug)]
pub struct DiskShaderParams {
    pub temperature_profile: TemperatureProfile,
    pub emissivity_profile: EmissivityProfile,
    pub doppler_factor: f32, // Multiplier for Doppler effect (1.0 = physical)
    pub redshift_factor: f32, // Multiplier for gravitational redshift (1.0 = physical)
    pub beaming_factor: f32, // Multiplier for relativistic beaming (1.0 = physical)
    pub turbulence_strength: f32, // Amplitude of time-dependent turbulence
    pub spiral_strength: f32, // Amplitude of spiral density waves
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TemperatureProfile {
    ShakuraSunyaev, // Full T(r) with inner boundary
    PowerLaw { exponent: f32 },
    Isothermal { temp_k: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EmissivityProfile {
    PowerLaw { exponent: f32 },
    Constant,
}

impl Default for DiskShaderParams {
    fn default() -> Self {
        Self {
            temperature_profile: TemperatureProfile::ShakuraSunyaev,
            emissivity_profile: EmissivityProfile::PowerLaw { exponent: -2.0 },
            doppler_factor: 1.0,
            redshift_factor: 1.0,
            beaming_factor: 1.0,
            turbulence_strength: 0.1,
            spiral_strength: 0.05,
        }
    }
}

/// Shade a point on the accretion disk with full relativistic effects.
///
/// Uses deterministic per-pixel RNG for turbulence when x, y are provided.
/// Requires actual photon direction at the disk crossing for correct Doppler/beaming.
/// master_seed is used to vary the turbulence pattern across different renders.
#[allow(clippy::too_many_arguments)]
pub fn shade_disk(
    radius: f32,
    position: Vec3,
    disk: &AccretionDisk,
    params: &PhysicsParams,
    shader_params: &DiskShaderParams,
    time: f32,
    x: Option<u32>,
    y: Option<u32>,
    photon_dir: Vec3, // Actual ray direction at disk crossing
    master_seed: u64, // Seed for turbulence variation
) -> Pixel {
    let metric = &params.metric;

    // --- Temperature profile ---
    let temp = match shader_params.temperature_profile {
        TemperatureProfile::ShakuraSunyaev => {
            // Full Shakura-Sunyaev with inner boundary condition
            crate::physics::disk_temperature(radius, disk.inner_radius, 8000.0)
        }
        TemperatureProfile::PowerLaw { exponent } => {
            disk_temperature_power_law(radius, disk.inner_radius, 8000.0, exponent)
        }
        TemperatureProfile::Isothermal { temp_k } => temp_k,
    };

    // --- Emissivity profile ---
    let emissivity = match shader_params.emissivity_profile {
        EmissivityProfile::PowerLaw { exponent } => {
            disk_emissivity_power_law(radius, disk.inner_radius, 1.0, exponent)
        }
        EmissivityProfile::Constant => 1.0,
    };

    // --- Base blackbody color ---
    let (_r_base, _g_base, _b_base) = crate::physics::blackbody_to_rgb(temp);

    // --- Disk velocity at this position ---
    let velocity = crate::physics::disk_velocity_vector(metric, position);

    // --- Relativistic intensity transformation ---
    // I_obs = I_emit * g_grav * g_Doppler^4
    // where g_Doppler = 1 / (γ * (1 + v·n))

    // Gravitational redshift factor (energy shift)
    let g_grav = crate::physics::gravitational_redshift(metric, radius);

    // Doppler factor for energy shift
    let g_doppler = crate::physics::doppler_factor(velocity, photon_dir);

    // Relativistic beaming: intensity scales as g_Doppler^4
    // Total intensity factor = g_grav * (g_Doppler)^4
    let beaming = g_doppler.powi(4);
    let _intensity_factor = g_grav * beaming;

    // Apply redshift/beaming multipliers for artistic control
    let g_grav_adj = 1.0 + (g_grav - 1.0) * shader_params.redshift_factor;
    let beaming_adj = 1.0 + (beaming - 1.0) * shader_params.beaming_factor;

    // --- Doppler shifts temperature for color ---
    // The observed temperature is shifted by the Doppler factor
    // But only the approaching side gets blueshifted, receding gets redshifted
    let temp_observed = temp * g_doppler;
    let (r_d, g_d, b_d) = crate::physics::blackbody_to_rgb(temp_observed.clamp(1000.0, 40000.0));
    let mut color = Pixel::new(r_d, g_d, b_d) * emissivity * (g_grav_adj * beaming_adj);

    // --- Multi-scale turbulence ---
    if shader_params.turbulence_strength > 0.0 {
        let turb = if let (Some(x), Some(y)) = (x, y) {
            // Deterministic per-pixel turbulence with multiple octaves
            // Include master_seed to vary turbulence pattern across renders
            let mut turb_rng =
                crate::rng::LcgRng::new(((x as u64) << 32) | (y as u64) ^ master_seed);

            // 4 octaves of turbulence
            let mut turb_total = 0.0;
            let mut amplitude = 1.0;
            let mut _frequency = 1.0;

            for _ in 0..4 {
                let nx = turb_rng.next_f32() * 2.0 - 1.0;
                let ny = turb_rng.next_f32() * 2.0 - 1.0;
                let noise = (nx + ny) * 0.5;

                turb_total += noise * amplitude;
                amplitude *= 0.5;
                _frequency *= 2.0;
            }

            // Time evolution
            (time * 0.5 + turb_total).sin().abs()
        } else {
            // Fallback: simple time-varying turbulence
            let mut turb_rng = crate::rng::LcgRng::new((radius * 1e6) as u64 ^ master_seed);
            let noise = turb_rng.next_f32();
            ((radius * 8.0 - time * 2.0 + noise * 1000.0).sin() + 1.0) * 0.5
        };

        let turbulence = 1.0 + turb * shader_params.turbulence_strength;
        color = color * turbulence;
    }

    // --- Spiral density waves ---
    if shader_params.spiral_strength > 0.0 {
        // Compute cylindrical coordinates
        let phi = position.z.atan2(position.x); // atan2(z, x) for X-Z plane
        let spiral = crate::physics::spiral_density_wave(
            radius, phi, time, 2,   // 2-armed spiral
            0.3, // pitch angle ~17 degrees
            0.5, // pattern speed
        );

        let spiral_mod = 1.0 + (spiral - 0.5) * shader_params.spiral_strength;
        color = color * spiral_mod;
    }

    // --- Radial turbulence modulation ---
    // Add small-scale radial variations
    if shader_params.turbulence_strength > 0.0 && x.is_some() {
        let mut rng = crate::rng::LcgRng::new((radius * 1e4) as u64 ^ (time as u64) << 16);
        let radial_noise = rng.next_f32() - 0.5;
        let radial_mod = 1.0 + radial_noise * shader_params.turbulence_strength * 0.2;
        color = color * radial_mod;
    }

    color.clamp()
}

/// Power-law temperature profile: T(r) = T_in * (r_in/r)^exponent
fn disk_temperature_power_law(r: f32, r_in: f32, t_in: f32, exponent: f32) -> f32 {
    if r <= r_in {
        return t_in;
    }
    t_in * (r_in / r).powf(-exponent)
}

/// Power-law emissivity profile: ε(r) = ε_in * (r_in/r)^exponent
fn disk_emissivity_power_law(r: f32, r_in: f32, eps_in: f32, exponent: f32) -> f32 {
    if r <= r_in {
        return eps_in;
    }
    eps_in * (r_in / r).powf(-exponent)
}

/// Preset configurations for different visual styles.
pub mod presets {
    use super::*;

    pub fn default_preset() -> DiskShaderParams {
        DiskShaderParams {
            temperature_profile: TemperatureProfile::ShakuraSunyaev,
            emissivity_profile: EmissivityProfile::PowerLaw { exponent: -2.0 },
            doppler_factor: 1.0,
            redshift_factor: 1.0,
            beaming_factor: 1.0,
            turbulence_strength: 0.1,
            spiral_strength: 0.05,
        }
    }

    pub fn interstellar_preset() -> DiskShaderParams {
        DiskShaderParams {
            temperature_profile: TemperatureProfile::ShakuraSunyaev,
            emissivity_profile: EmissivityProfile::PowerLaw { exponent: -2.0 },
            doppler_factor: 1.0,
            redshift_factor: 0.8,
            beaming_factor: 1.2,
            turbulence_strength: 0.15,
            spiral_strength: 0.08,
        }
    }

    pub fn scientific_preset() -> DiskShaderParams {
        DiskShaderParams {
            temperature_profile: TemperatureProfile::ShakuraSunyaev,
            emissivity_profile: EmissivityProfile::PowerLaw { exponent: -2.0 },
            doppler_factor: 1.0,
            redshift_factor: 1.0,
            beaming_factor: 1.0,
            turbulence_strength: 0.0,
            spiral_strength: 0.0,
        }
    }

    pub fn high_contrast_preset() -> DiskShaderParams {
        DiskShaderParams {
            temperature_profile: TemperatureProfile::ShakuraSunyaev,
            emissivity_profile: EmissivityProfile::PowerLaw { exponent: -2.0 },
            doppler_factor: 1.0,
            redshift_factor: 1.0,
            beaming_factor: 1.5,
            turbulence_strength: 0.0,
            spiral_strength: 0.0,
        }
    }
}
