use crate::math::Vec3;
use crate::physics::PhysicsParams;
use crate::renderer::backend::Pixel;
use crate::scene::AccretionDisk;

/// Parameters controlling disk shading.
#[derive(Clone, Copy, Debug)]
pub struct DiskShaderParams {
    /// Peak blackbody temperature at the inner edge, in kelvin. The disk runs
    /// from near-white gold here down to deep orange at the outer edge.
    pub inner_temperature_k: f32,
    /// Overall emissivity scale, i.e. how bright the disk is. Values above 1
    /// deliberately push the inner disk toward tone-mapping bloom.
    pub brightness_scale: f32,
    /// Multiplier on the Doppler energy shift (1.0 = physical).
    pub doppler_factor: f32,
    /// Multiplier on the gravitational redshift (1.0 = physical).
    pub redshift_factor: f32,
    /// Multiplier on relativistic beaming (1.0 = physical).
    pub beaming_factor: f32,
    /// Amplitude of the plasma turbulence.
    pub turbulence_strength: f32,
    /// Amplitude of the spiral density wave.
    pub spiral_strength: f32,
    /// Orbital pattern speed (radians per second) for the plasma structure.
    pub pattern_speed: f32,
}

impl Default for DiskShaderParams {
    fn default() -> Self {
        Self {
            inner_temperature_k: 3_600.0,
            brightness_scale: 2.5,
            doppler_factor: 1.0,
            redshift_factor: 1.0,
            beaming_factor: 1.0,
            turbulence_strength: 0.1,
            spiral_strength: 0.05,
            pattern_speed: 0.35,
        }
    }
}

/// Shade a point on the accretion disk with full relativistic effects.
///
/// Everything is a function of the world-space position and the photon
/// direction at the crossing, so no per-pixel or per-frame RNG is needed and
/// the result is reproducible from the position alone.
pub fn shade_disk(
    radius: f32,
    position: Vec3,
    disk: &AccretionDisk,
    params: &PhysicsParams,
    shader_params: &DiskShaderParams,
    time: f32,
    photon_dir: Vec3, // Photon propagation direction at the crossing
) -> Pixel {
    let metric = &params.metric;

    // --- Temperature profile: Shakura-Sunyaev with the zero-torque
    //     inner boundary condition ---
    let temp = crate::physics::disk_temperature(
        radius,
        disk.inner_radius,
        shader_params.inner_temperature_k,
    );

    // --- Emissivity: power law in radius ---
    let emissivity = crate::physics::disk_emissivity(radius, disk.inner_radius, 1.0, 2.0)
        * shader_params.brightness_scale;

    // --- Disk velocity at this position ---
    let velocity = crate::physics::disk_velocity_vector(metric, position);

    // --- Relativistic intensity transformation ---
    // Gravitational redshift factor (energy shift).
    let g_grav = crate::physics::gravitational_redshift(metric, radius);
    // Doppler factor for energy shift.
    let g_doppler = crate::physics::doppler_factor(velocity, photon_dir);
    // Relativistic beaming: intensity scales as g_Doppler^4, so the
    // approaching side of the disk is dramatically brighter than the receding
    // side.
    let beaming = g_doppler.powi(4);

    // Artistic gains on the physical factors.
    let g_grav_adj = 1.0 + (g_grav - 1.0) * shader_params.redshift_factor;
    let beaming_adj = 1.0 + (beaming - 1.0) * shader_params.beaming_factor;

    // --- Doppler shifts temperature for colour ---
    // The observed temperature shifts by g_Doppler: blueshift on the
    // approaching side, redshift on the receding side.
    let temp_observed = (temp * g_doppler).clamp(1000.0, 40000.0);
    let (r, g, b) = crate::physics::blackbody_to_rgb(temp_observed);
    let mut color = Pixel::new(r, g, b) * emissivity * (g_grav_adj * beaming_adj);

    // --- Multi-scale plasma turbulence ---
    //
    // Anchored in world space, on the disk's own (radius, azimuth) grid, and
    // advected azimuthally so the pattern orbits. Keying it on the pixel
    // instead would glue the pattern to the frame, which is why orbiting the
    // camera used to look like nothing moved: the turbulence was rotating
    // with the viewer rather than with the disk.
    if shader_params.turbulence_strength > 0.0 {
        // Azimuth in the disk plane, offset by the orbital phase at this
        // radius so the whole pattern sweeps around the black hole. Inner
        // material orbits faster, which stretches the turbulence into arcs.
        let azimuth = position.z.atan2(position.x);
        let orbital_phase = time * shader_params.pattern_speed * (6.0 / radius).sqrt();
        let az = azimuth + orbital_phase;

        let turb = crate::physics::turbulence_noise(radius, az, 4) * 0.5 + 0.5;
        let shear = (radius * 6.0 - orbital_phase * 3.0).sin() * 0.5 + 0.5;
        let combined = turb * 0.75 + shear * 0.25;

        color = color * (1.0 + combined * shader_params.turbulence_strength);
    }

    // --- Spiral density wave ---
    if shader_params.spiral_strength > 0.0 {
        let phi = position.z.atan2(position.x);
        let spiral = crate::physics::spiral_density_wave(
            radius,
            phi,
            time,
            2,
            0.3,
            shader_params.pattern_speed,
        );
        color = color * (1.0 + (spiral - 0.5) * shader_params.spiral_strength);
    }

    // Return HDR. The final clamp happens in the tone mapper, which needs
    // values above 1 for the hot inner disk to have somewhere to go.
    Pixel::new(
        if color.r.is_finite() {
            color.r.max(0.0)
        } else {
            0.0
        },
        if color.g.is_finite() {
            color.g.max(0.0)
        } else {
            0.0
        },
        if color.b.is_finite() {
            color.b.max(0.0)
        } else {
            0.0
        },
    )
}

/// Preset configurations for different visual styles.
///
/// The presets differ mainly in how far the physical model is pushed toward
/// the cinematic look versus a neutral, interpretable rendering. All of them
/// share the same physics (Shakura-Sunyaev temperature, Keplerian rotation,
/// gravitational redshift and relativistic beaming); only the artistic gains
/// differ.
pub mod presets {
    use super::*;

    /// Neutral reference look: physical constants, moderate turbulence.
    pub fn default_preset() -> DiskShaderParams {
        DiskShaderParams::default()
    }

    /// The Interstellar look: brilliant white-gold inner disk falling off to
    /// deep orange, strong relativistic beaming on the approaching side, and
    /// restrained plasma structure.
    pub fn interstellar_preset() -> DiskShaderParams {
        DiskShaderParams {
            inner_temperature_k: 3_700.0,
            brightness_scale: 3.0,
            redshift_factor: 0.8,
            beaming_factor: 1.15,
            turbulence_strength: 0.12,
            spiral_strength: 0.06,
            pattern_speed: 0.45,
            ..Default::default()
        }
    }

    /// Neutral exposure, no post-processing: for comparing against the
    /// physics rather than for looking at.
    pub fn scientific_preset() -> DiskShaderParams {
        DiskShaderParams {
            inner_temperature_k: 3_600.0,
            brightness_scale: 2.0,
            ..Default::default()
        }
    }

    /// Punchier beaming and a flatter falloff: maximum left/right asymmetry.
    pub fn high_contrast_preset() -> DiskShaderParams {
        DiskShaderParams {
            inner_temperature_k: 4_000.0,
            brightness_scale: 4.0,
            beaming_factor: 1.5,
            turbulence_strength: 0.0,
            spiral_strength: 0.0,
            pattern_speed: 0.45,
            ..Default::default()
        }
    }
}
