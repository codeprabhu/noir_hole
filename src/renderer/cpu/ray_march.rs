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
    /// Maximum number of disk crossings to track (for lensed images)
    pub max_disk_crossings: u32,
}

impl Default for RayMarchConfig {
    fn default() -> Self {
        Self {
            max_steps: 256,
            adaptive: true,
            min_step: 0.01,
            max_step: 0.5,
            error_tolerance: 1e-3,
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
#[allow(clippy::too_many_arguments)]
pub fn trace_ray(
    ray: Ray,
    scene: &Scene,
    params: &PhysicsParams,
    config: &RayMarchConfig,
    shader_params: &crate::renderer::cpu::disk_shader::DiskShaderParams,
    x: u32,
    y: u32,
    time: f32,
    master_seed: u64,
) -> Pixel {
    let mut crossings: heapless::Vec<DiskCrossing, 4> = heapless::Vec::new();
    let result = integrate_geodesic(ray, params, config, &mut crossings);

    // Shade each disk crossing and accumulate.
    //
    // Higher-order images are individually dimmer (longer path ⇒ more
    // gravitational redshift, and the specific intensity is diluted), but
    // near the critical impact parameter the images converge, so the photon
    // ring appears as a bright annulus just outside the shadow edge.
    let mut accumulated_color = Pixel::BLACK;

    for crossing in &crossings {
        let disk_color = crate::renderer::cpu::disk_shader::shade_disk(
            crossing.radius,
            crossing.position,
            &scene.accretion_disk,
            params,
            shader_params,
            time,
            Some(x),
            Some(y),
            crossing.direction, // Photon propagation direction at the crossing
            master_seed,
        );

        let weight = if crossing.crossing_index == 0 {
            1.0
        } else if crossing.crossing_index == 1 {
            0.8
        } else {
            0.6
        };
        accumulated_color += disk_color * weight;
    }

    if crossings.is_empty() {
        match result {
            GeodesicResult::Captured { .. } => return Pixel::BLACK,
            _ => return shade_starfield(ray, scene, x, y, time, master_seed),
        }
    }

    accumulated_color.clamp()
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
fn shade_starfield(ray: Ray, scene: &Scene, x: u32, y: u32, time: f32, master_seed: u64) -> Pixel {
    let starfield = &scene.starfield;

    let seed = hash_direction(ray.direction)
        ^ starfield.seed as u32
        ^ (x << 16)
        ^ y
        ^ (master_seed as u32);
    let mut star_rng = LcgRng::new(seed as u64);

    // Star density
    if star_rng.next_u32() % 10000 > (starfield.density * 10000.0) as u32 {
        return Pixel::BLACK;
    }

    let (temp_min, temp_max) = match starfield.color_distribution {
        crate::scene::ColorDistribution::Blackbody { temp_range_k } => temp_range_k,
        crate::scene::ColorDistribution::Uniform => (2000.0, 10000.0),
    };
    let temp = temp_min + star_rng.next_f32() * (temp_max - temp_min);
    let (r, g, b) = crate::physics::blackbody_to_rgb(temp);

    let twinkle = (time * 2.0 + star_rng.next_f32() * 0.01).sin() * 0.3 + 0.7;

    let mag = starfield.magnitude_range.0
        + star_rng.next_f32() * (starfield.magnitude_range.1 - starfield.magnitude_range.0);
    let brightness = 10.0_f32.powf(-mag / 2.5);

    Pixel::new(r, g, b) * brightness * twinkle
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
