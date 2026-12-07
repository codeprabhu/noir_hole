use crate::math::{Ray, Vec3};
use crate::physics::{
    DiskCrossing, GeodesicConfig, GeodesicResult, PhysicsParams, integrate_null_geodesic_orbital,
};
use crate::renderer::backend::Pixel;
use crate::rng::LcgRng;
use crate::scene::Scene;

/// Configuration for CPU ray marching.
#[derive(Clone, Copy, Debug)]
pub struct RayMarchConfig {
    pub max_steps: u32,
    pub adaptive: bool,
    pub min_step: f32,
    pub max_step: f32,
    pub error_tolerance: f32,
    /// Maximum angular progress (radians) per integration step.
    pub max_dphi: f32,
    /// Maximum radial progress (in M) per integration step.
    pub max_dr: f32,
    /// Maximum number of disk crossings to track (for lensed images)
    pub max_disk_crossings: u32,
}

impl Default for RayMarchConfig {
    fn default() -> Self {
        Self {
            max_steps: 384,
            adaptive: true,
            min_step: 0.01,
            max_step: 0.5,
            error_tolerance: 1e-3,
            max_dphi: 0.12,
            max_dr: 0.45,
            max_disk_crossings: 3, // Front + top lensed + bottom lensed
        }
    }
}

impl From<RayMarchConfig> for GeodesicConfig {
    fn from(cfg: RayMarchConfig) -> Self {
        GeodesicConfig {
            max_steps: cfg.max_steps,
            adaptive: cfg.adaptive,
            min_step: cfg.min_step,
            max_step: cfg.max_step,
            max_dphi: cfg.max_dphi,
            max_dr: cfg.max_dr,
            error_tolerance: cfg.error_tolerance,
        }
    }
}

/// Trace a single ray through the scene using the exact Schwarzschild
/// orbital-plane null geodesic (conserves E and L exactly).
///
/// Supports multiple disk crossings that emerge naturally from the geometry,
/// producing gravitational lensing:
/// - Crossing 0: Direct view of the front side of the disk
/// - Crossing 1: Lensed image of the rear side (appears above the BH)
/// - Crossing 2: Second lensed image (appears below the BH)
/// - Additional crossings: photon-ring contributions (rays that whipped
///   around the photon sphere before escaping)
pub fn trace_ray(
    ray: Ray,
    scene: &Scene,
    params: &PhysicsParams,
    config: &RayMarchConfig,
    shader_params: &crate::renderer::cpu::disk_shader::DiskShaderParams,
    time: f32,
) -> Pixel {
    let mut crossings: heapless::Vec<DiskCrossing, 4> = heapless::Vec::new();
    let result = integrate_geodesic(ray, params, config, &mut crossings);

    // No disk light on this ray. Sample the background along the bent
    // direction if the ray escaped; if it was captured, the shadow stays
    // black.
    if crossings.is_empty() {
        return match result {
            GeodesicResult::Captured { .. } => Pixel::BLACK,
            GeodesicResult::Escaped {
                final_direction, ..
            } => shade_starfield(final_direction, scene, time),
            _ => shade_starfield(ray.direction, scene, time),
        };
    }

    // The disk is optically thick, so only the first crossing along the ray
    // contributes: everything behind it is blocked by the disk itself.
    //
    // This is what makes the lensed images correct. A ray aimed at the upper
    // arc passes through the disk's inner hole (no crossing) and strikes the
    // far side once, so the arc survives. A ray aimed at the lower part of
    // the shadow strikes the near side first; wrapping around to the far side
    // afterwards used to add a second, unphysically bright glow on top of the
    // near disk, which read as the shadow's lower rim showing through the
    // disk. Taking only the first crossing removes that band and leaves the
    // near side's own radiance.
    let near = &crossings[0];

    // Keep the frame in HDR; the tone mapper owns the final clamp so the
    // bright inner disk can bloom.
    crate::renderer::cpu::disk_shader::shade_disk(
        near.radius,
        near.position,
        &scene.accretion_disk,
        params,
        shader_params,
        time,
        near.direction,
    )
}

/// Shared integration entry point (orbital-plane formulation).
fn integrate_geodesic(
    ray: Ray,
    params: &PhysicsParams,
    config: &RayMarchConfig,
    crossings: &mut heapless::Vec<DiskCrossing, 4>,
) -> GeodesicResult {
    let geodesic_config: GeodesicConfig = (*config).into();
    integrate_null_geodesic_orbital(ray, params, &geodesic_config, crossings, |_step| true)
}

/// Debug helper: trace a ray and return all disk crossings without shading.
/// Used by the lensing debug visualization layer.
///
/// Returns the crossings found (empty if ray was captured or escaped without
/// hitting the disk). The maximum number returned is capped at 4 (the
/// heapless vector capacity), which covers the direct image plus the first
/// three lensed orders that form the photon ring.
pub fn trace_ray_crossings(
    ray: Ray,
    params: &PhysicsParams,
    config: &RayMarchConfig,
) -> heapless::Vec<DiskCrossing, 4> {
    let mut crossings: heapless::Vec<DiskCrossing, 4> = heapless::Vec::new();
    integrate_geodesic(ray, params, config, &mut crossings);
    crossings
}

/// Shade a ray that escaped to the starfield.
///
/// The direction is the **gravitationally bent** direction at escape, so the
/// background is lensed exactly like the disk. Stars are keyed on world-space
/// direction cells, not on pixels, so they stay put as the camera moves.
///
/// Real skies are dominated by faint stars with a few bright ones, so the
/// magnitude distribution is drawn to be steeply weighted toward the faint
/// end rather than uniform. A small number of stars also get a subtle glow
/// that the bloom pass picks up, which is what separates a starfield from
/// field noise.
fn shade_starfield(dir: Vec3, scene: &Scene, time: f32) -> Pixel {
    let starfield = &scene.starfield;
    let density = starfield.density.clamp(0.0, 1.0);
    if density <= 0.0 {
        return Pixel::BLACK;
    }

    // One lattice, one RNG stream per cell. The three tiers draw sequentially
    // from the same stream rather than each seeding its own, which saves two
    // constructions on the overwhelming majority of rays that see no star.
    let cell = encode_cell(Vec3::new(
        dir.x * STAR_GRID.x,
        dir.y * STAR_GRID.y,
        dir.z * STAR_GRID.z,
    ));
    let salt = starfield.seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);

    let mut rng = LcgRng::new(cell ^ salt);

    // Bright anchor stars: rare and saturated.
    if rng.next_f32() < density * ANCHOR_FRACTION {
        return star_color(&mut rng, scene, time, true);
    }
    // Mid-tier stars.
    if rng.next_f32() < density * MID_FRACTION {
        return star_color(&mut rng, scene, time, false);
    }
    // Faint background population.
    if rng.next_f32() < density {
        return star_color(&mut rng, scene, time, false);
    }

    Pixel::BLACK
}

/// Resolution of the star lattice in direction units.
///
/// The unit sphere scaled by this resolves into roughly 4*pi*GRID^2 cells, so
/// at 1024 a cell is about 0.01 square degrees: a star spans 2-3 pixels at
/// 1080p and still persists as the camera moves a fraction of a degree. Much
/// coarser and stars turn into visible blocks; much finer and each star
/// survives only a single pixel, so the sky reshuffles when you look away.
const STAR_GRID: Vec3 = Vec3 {
    x: 1024.0,
    y: 1024.0,
    z: 1024.0,
};
/// Fraction of the anchor cell budget spent on the rare bright stars.
const ANCHOR_FRACTION: f32 = 0.06;
/// Fraction spent on mid-tier stars.
const MID_FRACTION: f32 = 0.30;

/// Draw a single star's colour and brightness from a seeded RNG.
fn star_color(rng: &mut LcgRng, scene: &Scene, time: f32, bright: bool) -> Pixel {
    let starfield = &scene.starfield;

    // Colour temperature across a wide stellar range: cool red giants
    // through solar-type to hot blue-white.
    let (temp_min, temp_max) = match starfield.color_distribution {
        crate::scene::ColorDistribution::Blackbody { temp_range_k } => temp_range_k,
        crate::scene::ColorDistribution::Uniform => (2200.0, 12_000.0),
    };
    let temp = temp_min + rng.next_f32().powf(2.0) * (temp_max - temp_min);
    let (r, g, b) = crate::physics::blackbody_to_rgb(temp);

    // Magnitude: steeply weighted to faint. Squaring the draw and cubing the
    // flux gives a sky dominated by dim stars with a handful of bright ones,
    // which is what a real distribution looks like.
    let (mag_min, mag_max) = starfield.magnitude_range;
    let t = rng.next_f32().powi(2);
    let mag = mag_min + t * (mag_max - mag_min);
    let mut flux = 10.0_f32.powf(-(mag - mag_min) * 0.9);

    // Bright anchor stars punch above their magnitude so they read as clearly
    // brighter rather than just differently coloured.
    if bright {
        flux *= 4.0;
    }

    // Slow, low-amplitude scintillation, deterministic per star.
    let twinkle = (time * 1.4 + rng.next_f32() * std::f32::consts::TAU).sin() * 0.10 + 1.0;

    Pixel::new(r, g, b) * (flux * twinkle)
}

/// Quantise a direction onto the star lattice and hash the integer cell.
fn encode_cell(p: Vec3) -> u64 {
    let x = p.x.floor() as i64;
    let y = p.y.floor() as i64;
    let z = p.z.floor() as i64;
    let mut h = (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (y as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9)
        ^ (z as u64).wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^ (h >> 31)
}

/// Simple hash of direction for reproducible star generation.
pub fn hash_direction(dir: Vec3) -> u32 {
    let x = (dir.x * 1e6) as i32;
    let y = (dir.y * 1e6) as i32;
    let z = (dir.z * 1e6) as i32;
    let mut h = (x as u32).wrapping_mul(73856093)
        ^ (y as u32).wrapping_mul(19349663)
        ^ (z as u32).wrapping_mul(83492791);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846ca68b);
    h ^ (h >> 16)
}

/// Fate of a traced ray, for diagnostics.
///
/// The shaded pixel cannot answer this: a ray that escapes into a dark patch of
/// starfield and a ray that fell through the horizon both come back black, so
/// counting "dark pixels" as shadow silently includes the background.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RayFate {
    Captured,
    Escaped,
    Disk,
}

impl From<RayFate> for usize {
    fn from(f: RayFate) -> Self {
        match f {
            RayFate::Captured => 0,
            RayFate::Escaped => 1,
            RayFate::Disk => 2,
        }
    }
}

/// Trace a ray and report only what happened to it, with no shading.
pub fn ray_fate(ray: Ray, params: &PhysicsParams, config: &RayMarchConfig) -> RayFate {
    let mut crossings: heapless::Vec<DiskCrossing, 4> = heapless::Vec::new();
    let result = integrate_geodesic(ray, params, config, &mut crossings);
    if !crossings.is_empty() {
        return RayFate::Disk;
    }
    match result {
        GeodesicResult::Captured { .. } => RayFate::Captured,
        _ => RayFate::Escaped,
    }
}
