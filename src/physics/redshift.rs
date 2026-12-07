use crate::math::Vec3;
use crate::physics::metric::SchwarzschildMetric;

/// Compute gravitational redshift factor for a photon.
///
/// For a photon emitted at radius r_emit and observed at infinity:
/// E_obs / E_emit = sqrt(1 - 2M/r_emit)
///
/// This is the purely gravitational part (no Doppler).
pub fn gravitational_redshift(metric: &SchwarzschildMetric, r_emit: f32) -> f32 {
    metric.gravitational_redshift(r_emit)
}

/// Compute relativistic Doppler factor for a moving emitter.
///
/// For an emitter with 4-velocity u^μ and photon 4-momentum k^μ:
/// g_Doppler = (k_μ u^μ)_obs / (k_ν u^ν)_emit
///
/// In the fluid rest frame (disk), for a photon observed at infinity:
/// g_Doppler = 1 / (γ * (1 + v · n))
/// where v is the 3-velocity of the emitter, n is the photon direction,
/// and γ = 1/sqrt(1-v²).
///
/// For a Keplerian disk in Schwarzschild:
/// v_φ = sqrt(M / (r - 2M))  (exact, as measured by local stationary observer)
pub fn doppler_factor(velocity: Vec3, photon_direction: Vec3) -> f32 {
    let v_squared = velocity.length_squared();
    if v_squared <= 0.0 {
        return 1.0;
    }

    let gamma = 1.0 / (1.0 - v_squared).sqrt();
    let v_dot_n = velocity.dot(photon_direction); // Positive if moving toward observer

    // Special relativistic Doppler: ν_obs/ν_emit = γ * (1 + v·n)
    // For energy: E_obs/E_emit = 1 / (γ * (1 + v·n))
    1.0 / (gamma * (1.0 + v_dot_n).max(0.01))
}

/// Compute relativistic beaming factor (Doppler boosting).
///
/// For a moving isotropic emitter, the observed specific intensity transforms as:
/// I_obs = I_emit * g⁴
/// where g = E_obs/E_emit is the total energy shift factor.
///
/// This accounts for:
/// - Photon energy shift (g)
/// - Photon arrival rate (g)
/// - Solid angle transformation (g²)
pub fn beaming_factor(velocity: Vec3, photon_direction: Vec3) -> f32 {
    let g = doppler_factor(velocity, photon_direction);
    g.powi(4)
}

/// Compute combined redshift factor (gravitational + Doppler).
///
/// Total energy shift: E_obs/E_emit = g_grav * g_Doppler
/// where g_grav = sqrt(1 - 2M/r) and g_Doppler = 1/(γ(1+v·n))
pub fn combined_redshift(
    metric: &SchwarzschildMetric,
    r_emit: f32,
    velocity: Vec3,
    photon_direction: Vec3,
) -> f32 {
    let g_grav = gravitational_redshift(metric, r_emit);
    let g_doppler = doppler_factor(velocity, photon_direction);
    g_grav * g_doppler
}

/// Compute the full observed intensity factor including beaming.
///
/// I_obs/I_emit = g_grav * g_Doppler⁴
/// = g_grav * (1/(γ(1+v·n)))⁴
pub fn observed_intensity_factor(
    metric: &SchwarzschildMetric,
    r_emit: f32,
    velocity: Vec3,
    photon_direction: Vec3,
) -> f32 {
    let g_grav = gravitational_redshift(metric, r_emit);
    let g_beam = beaming_factor(velocity, photon_direction);
    g_grav * g_beam
}

/// Compute disk rotation velocity at radius r for a Keplerian disk.
///
/// In Schwarzschild, the angular velocity of a circular orbit is:
/// Ω = sqrt(M / r³)
///
/// The linear velocity as measured by a LOCAL STATIONARY OBSERVER at r is:
/// v = r * Ω / sqrt(1 - 2M/r) = sqrt(M/r) / sqrt(1 - 2M/r)
///
/// This is the EXACT formula for the 3-velocity measured in the local
/// orthonormal frame of a stationary observer at radius r.
pub fn disk_rotation_velocity(metric: &SchwarzschildMetric, r: f32) -> f32 {
    let m = metric.mass;
    let r = r.max(metric.horizon_radius() + 1e-6);

    // Angular velocity: Ω = sqrt(M/r³)
    let omega = (m / (r * r * r)).sqrt();

    // Linear velocity as measured by local stationary observer:
    // v = r * Ω / sqrt(1 - 2M/r)
    let v = r * omega / (1.0 - 2.0 * m / r).sqrt();

    v.min(0.99) // Cap below c
}

/// Get the 3-velocity vector for a particle in Keplerian orbit at position pos.
///
/// Velocity is in the φ direction: v = v_φ * (-z, 0, x) / sqrt(x²+z²) for Y-up coords
/// where pos = (x, y, z) and the disk is in the X-Z plane (y=0).
pub fn disk_velocity_vector(metric: &SchwarzschildMetric, pos: Vec3) -> Vec3 {
    let r_cyl = (pos.x * pos.x + pos.z * pos.z).sqrt();
    if r_cyl < 1e-6 {
        return Vec3::ZERO;
    }

    let v_mag = disk_rotation_velocity(metric, r_cyl);

    // φ-hat direction in X-Z plane: (-z/r, 0, x/r) for counter-clockwise when viewed from +Y
    Vec3::new(-pos.z / r_cyl, 0.0, pos.x / r_cyl) * v_mag
}

/// Temperature profile for a thin accretion disk (Shakura-Sunyaev).
///
/// T(r) = T_0 * (r_in/r)^{3/4} * (1 - √(r_in/r))^{1/4}
///
/// The second factor is the zero-torque inner boundary condition (Novikov-
/// Thorne): the viscous stress — and hence the dissipation rate — vanishes at
/// the inner edge, so the temperature also drops there. The raw profile goes
/// to exactly 0 at r_in, which would black out the hottest, most prominent
/// part of the disk, so a small floor is applied.
pub fn disk_temperature(r: f32, r_in: f32, t_in: f32) -> f32 {
    if r <= r_in {
        return t_in;
    }

    let ratio = r_in / r;
    let power_law = ratio.powf(0.75);
    // Floor the boundary factor so the inner edge stays visible.
    let inner_boundary = (1.0 - ratio.sqrt()).max(0.05).powf(0.25);

    t_in * power_law * inner_boundary
}

/// Temperature profile for accretion disk (simplified power law).
/// T(r) ∝ r^{-3/4} - for use when inner boundary effects are not desired.
pub fn disk_temperature_power_law(r: f32, r_in: f32, t_in: f32) -> f32 {
    if r <= r_in {
        return t_in;
    }
    t_in * (r_in / r).powf(0.75)
}

/// Emissivity profile for accretion disk.
///
/// For optically thick disk: ε ∝ T⁴ ∝ r^{-3}
/// For visual purposes, we use a less steep profile (r^{-2}) to keep outer disk visible.
pub fn disk_emissivity(r: f32, r_in: f32, eps_in: f32) -> f32 {
    if r <= r_in {
        return eps_in;
    }
    eps_in * (r_in / r).powi(2)
}

/// Emissivity profile for accretion disk (power law with configurable exponent).
pub fn disk_emissivity_power_law(r: f32, r_in: f32, eps_in: f32, exponent: f32) -> f32 {
    if r <= r_in {
        return eps_in;
    }
    eps_in * (r_in / r).powf(-exponent)
}

/// Convert blackbody temperature to RGB.
///
/// Uses the Tanner Helland algorithm, which works in units of 100 K: the
/// input is divided by 100 and the thresholds are 66 (=6600 K) and 19
/// (=1900 K). Getting this scaling wrong makes every temperature clamp to
/// white, which is why this is spelled out explicitly here.
pub fn blackbody_to_rgb(temp_k: f32) -> (f32, f32, f32) {
    let t = (temp_k.clamp(1000.0, 40000.0)) / 100.0;

    // Red
    let r = if t <= 66.0 {
        255.0
    } else {
        (329.699 * (t - 60.0).powf(-0.133_205)).clamp(0.0, 255.0)
    };

    // Green
    let g = if t <= 66.0 {
        (99.471 * t.ln() - 161.120).clamp(0.0, 255.0)
    } else {
        (288.122 * (t - 60.0).powf(-0.075_515)).clamp(0.0, 255.0)
    };

    // Blue
    let b = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        (138.518 * (t - 10.0).ln() - 305.045).clamp(0.0, 255.0)
    };

    (r / 255.0, g / 255.0, b / 255.0)
}

/// Multi-scale turbulence for accretion disk.
///
/// Generates deterministic turbulence using multiple octaves of noise.
/// Returns a value in [0, 1] representing turbulence intensity.
pub fn disk_turbulence(
    r: f32,
    phi: f32,
    time: f32,
    seed: u64,
    octaves: u32,
    persistence: f32,
    lacunarity: f32,
) -> f32 {
    use crate::rng::LcgRng;

    let mut total = 0.0;
    let mut amplitude = 1.0;
    let mut frequency = 1.0;
    let mut max_value = 0.0;

    // Create base RNG from seed
    let mut base_rng = LcgRng::new(seed);

    for _ in 0..octaves {
        // Hash the coordinates to get pseudo-random values
        let mut octave_rng = LcgRng::new(base_rng.next_u64());

        // Generate noise at this frequency
        let x = (r * frequency * phi.cos()) as i32;
        let y = (r * frequency * phi.sin()) as i32;
        let z = (time * frequency * 0.1) as i32;

        let hash = octave_rng.next_u32()
            ^ ((x as u32).wrapping_mul(73856093))
            ^ ((y as u32).wrapping_mul(19349663))
            ^ ((z as u32).wrapping_mul(83492791));

        // Convert to [-1, 1]
        let noise = (hash as f32 / u32::MAX as f32) * 2.0 - 1.0;

        total += noise * amplitude;
        max_value += amplitude;

        amplitude *= persistence;
        frequency *= lacunarity;
    }

    // Normalize and map to [0, 1]
    (total / max_value + 1.0) * 0.5
}

/// Spiral density wave for accretion disk.
///
/// Generates a spiral pattern that modulates density/emissivity.
/// Pattern: m-armed spiral with pitch angle p.
pub fn spiral_density_wave(
    r: f32,
    phi: f32,
    time: f32,
    m: u32,     // Number of arms
    pitch: f32, // Pitch angle in radians
    pattern_speed: f32,
) -> f32 {
    // Spiral phase: m * (phi - (1/tan(p)) * ln(r/r0)) - pattern_speed * time
    let r0 = 6.0; // Reference radius
    let phase = m as f32 * (phi - (1.0 / pitch.tan()) * (r / r0).ln()) - pattern_speed * time;

    // Smooth spiral density modulation
    (phase.cos() + 1.0) * 0.5
}
