use crate::math::Vec3;
use crate::physics::metric::SchwarzschildMetric;

/// Gravitational redshift for a photon emitted at radius `r` and observed
/// at infinity: E_obs / E_emit = sqrt(1 - 2M/r).
pub fn gravitational_redshift(metric: &SchwarzschildMetric, r_emit: f32) -> f32 {
    metric.gravitational_redshift(r_emit)
}

/// Relativistic Doppler factor for a moving emitter.
///
/// For an emitter with 3-velocity `v` and a photon travelling in direction
/// `n` (emitter towards observer), the observed-to-emitted energy ratio is
/// 1 / (gamma * (1 + v . n)).
pub fn doppler_factor(velocity: Vec3, photon_direction: Vec3) -> f32 {
    let v_squared = velocity.length_squared();
    if v_squared <= 0.0 {
        return 1.0;
    }
    let gamma = 1.0 / (1.0 - v_squared).sqrt();
    let v_dot_n = velocity.dot(photon_direction);
    1.0 / (gamma * (1.0 + v_dot_n).max(0.01))
}

/// Linear speed of a circular Keplerian orbit at radius `r`, as measured by a
/// local stationary observer: v = sqrt(M/r) / sqrt(1 - 2M/r).
pub fn disk_rotation_velocity(metric: &SchwarzschildMetric, r: f32) -> f32 {
    let m = metric.mass;
    let r = r.max(metric.horizon_radius() + 1e-6);
    let omega = (m / (r * r * r)).sqrt();
    (r * omega / (1.0 - 2.0 * m / r).sqrt()).min(0.99)
}

/// 3-velocity of the disk material at a position, tangential to the orbit.
pub fn disk_velocity_vector(metric: &SchwarzschildMetric, pos: Vec3) -> Vec3 {
    let r_cyl = (pos.x * pos.x + pos.z * pos.z).sqrt();
    if r_cyl < 1e-6 {
        return Vec3::ZERO;
    }
    let v = disk_rotation_velocity(metric, r_cyl);
    // Azimuthal direction in the X-Z plane for counter-clockwise seen from +Y.
    Vec3::new(-pos.z / r_cyl, 0.0, pos.x / r_cyl) * v
}

/// Temperature profile of a thin accretion disk (Shakura-Sunyaev).
///
/// T(r) = T_in * (r_in/r)^{3/4} * (1 - sqrt(r_in/r))^{1/4}
///
/// The second factor is the zero-torque inner boundary condition: viscous
/// stress, and therefore dissipation, vanishes at the inner edge. The raw
/// profile reaches exactly zero there, which would black out the hottest and
/// most prominent part of the disk, so a small floor is applied.
pub fn disk_temperature(r: f32, r_in: f32, t_in: f32) -> f32 {
    if r <= r_in {
        return t_in;
    }
    let ratio = r_in / r;
    let power_law = ratio.powf(0.75);
    let inner_boundary = (1.0 - ratio.sqrt()).max(0.05).powf(0.25);
    t_in * power_law * inner_boundary
}

/// Emissivity profile of the disk, a power law in radius.
pub fn disk_emissivity(r: f32, r_in: f32, eps_in: f32, exponent: f32) -> f32 {
    if r <= r_in {
        return eps_in;
    }
    eps_in * (r_in / r).powf(-exponent)
}

/// Convert a blackbody temperature to RGB.
///
/// Uses the Tanner Helland algorithm, which works in units of 100 K: the
/// input is divided by 100 and the thresholds are 66 (=6600 K) and 19
/// (=1900 K). Getting this scaling wrong makes every temperature clamp to
/// white, which is why it is spelled out here.
pub fn blackbody_to_rgb(temp_k: f32) -> (f32, f32, f32) {
    let t = (temp_k.clamp(1000.0, 40000.0)) / 100.0;

    let mut g;
    let mut b;

    if t >= 66.0 {
        // Hot: white-blue, both channels saturate on the blue side.
        let r = 329.699 * (t - 60.0).powf(-0.133_205);
        g = 288.122 * (t - 60.0).powf(-0.075_515);
        b = 255.0;
        let _ = &mut g;
        let _ = &mut b;
        return (
            r.clamp(0.0, 255.0) / 255.0,
            g.clamp(0.0, 255.0) / 255.0,
            b / 255.0,
        );
    }

    // Cool. log(t) is shared between green and blue.
    let lt = t.ln();

    let r = 255.0;
    g = 99.471 * lt - 161.120;

    if t <= 19.0 {
        b = 0.0;
    } else {
        b = 138.518 * (t - 10.0).ln() - 305.045;
    }

    (
        r / 255.0,
        g.clamp(0.0, 255.0) / 255.0,
        b.clamp(0.0, 255.0) / 255.0,
    )
}

/// Multi-scale spiral density wave across the disk.
///
/// phase = m*phi - (m/tan(pitch))*ln(r/r0) - speed*t
pub fn spiral_density_wave(
    r: f32,
    phi: f32,
    time: f32,
    m: u32,
    pitch: f32,
    pattern_speed: f32,
) -> f32 {
    let r0 = 6.0;
    let phase = m as f32 * (phi - (1.0 / pitch.tan()) * (r / r0).ln()) - pattern_speed * time;
    (phase.cos() + 1.0) * 0.5
}

/// Deterministic value noise in polar coordinates, used for disk structure.
///
/// The coordinate system is polar on purpose: the disk is a flat rotating
/// sheet, so noise in (radius, azimuth) with a shear term gives the streaked,
/// spiralling look of plasma. Keying on radius and azimuth rather than on x
/// and y also means the pattern stays attached to the material — orbiting the
/// camera carries it around the black hole instead of leaving it painted to
/// the screen.
pub fn turbulence_noise(radius: f32, azimuth: f32, octaves: u32) -> f32 {
    let mut total = 0.0f32;
    let mut amplitude = 1.0f32;
    let mut frequency = 1.0f32;
    let mut norm = 0.0f32;

    for octave in 0..octaves {
        let r = radius * frequency;
        let a = azimuth * frequency;
        let hash = polar_hash(r, a, octave as u64);
        total += ((hash as f32 / u64::MAX as f32) * 2.0 - 1.0) * amplitude;
        norm += amplitude;
        amplitude *= 0.5;
        frequency *= 2.0;
    }

    if norm > 0.0 { total / norm } else { 0.0 }
}

/// Hash a polar cell to a 64-bit value. Quantising both coordinates first
/// gives a stable per-cell value, so the noise does not shimmer when the
/// camera moves. Radius cells are wider than azimuth cells so the noise reads
/// as elongated arcs rather than squares.
fn polar_hash(r: f32, a: f32, octave: u64) -> u64 {
    let ri = (r * 3.0).floor() as i64;
    let ai = (a * 12.0).floor() as i64;

    let mut h = (ri as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (ai as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9)
        ^ octave.wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^ (h >> 31)
}

/// Radial detail of the plasma, fixed in the material frame.
///
/// A value-noise sum in radius only. Because it does not depend on azimuth
/// or time it describes *which* parcel of gas this is — the identity of a
/// swirl — which is what makes the disk look like a coherent rotating sheet
/// rather than a screen-space texture.
pub fn radial_noise(radius: f32, octaves: u32) -> f32 {
    let mut total = 0.0f32;
    let mut amplitude = 1.0f32;
    let mut frequency = 1.0f32;
    let mut norm = 0.0f32;

    for octave in 0..octaves {
        let r = radius * frequency;
        let ri = (r * 4.0).floor() as i64;
        // Smooth the cell into the next so the detail is continuous rather
        // than blocky.
        let frac = (r * 4.0 - ri as f32).clamp(0.0, 1.0);
        let smooth = frac * frac * (3.0 - 2.0 * frac);

        let h0 = radial_hash(ri, octave as u64);
        let h1 = radial_hash(ri + 1, octave as u64);
        let v0 = (h0 as f32 / u64::MAX as f32) * 2.0 - 1.0;
        let v1 = (h1 as f32 / u64::MAX as f32) * 2.0 - 1.0;
        let value = v0 + (v1 - v0) * smooth;

        total += value * amplitude;
        norm += amplitude;
        amplitude *= 0.5;
        frequency *= 2.0;
    }

    if norm > 0.0 { total / norm } else { 0.0 }
}

fn radial_hash(ri: i64, octave: u64) -> u64 {
    let mut h = (ri as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ octave.wrapping_mul(0x2545_f491_4f6c_dd1d);
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 27;
    h.wrapping_mul(0x94d0_49bb_1331_11eb)
}

/// Azimuthal plasma structure: smooth waves that translate with the orbital
/// phase, so the disk visibly spins.
///
/// Two arms dominate. That is the legible count: a two-armed spiral shifts by
/// a large fraction of its own period for a small phase advance, whereas the
/// five-plus arms this used to carry read as a fine static texture that no
/// amount of rotation makes obvious. A third arm and a fine lobe sit on top
/// for detail, and all of them are plain sinusoids, which is what gives clean
/// translation instead of a quantised crawl.
pub fn azimuthal_pattern(azimuth: f32, radius: f32) -> f32 {
    // Two arms close in, three further out, as a differential-rotation disk
    // would wind them.
    let arms = if radius < 11.0 { 2.0 } else { 3.0 };

    let main = (arms * azimuth).sin();
    let third = (3.0 * azimuth + 0.7).sin() * 0.40;
    let fine = (5.0 * azimuth + 1.9).cos() * 0.20;

    (main + third + fine) / 1.60
}
