use crate::math::{Ray, Vec3};
use crate::renderer::backend::Pixel;
use crate::scene::Starfield;

/// Configuration for starfield generation.
#[derive(Clone, Copy, Debug)]
pub struct StarfieldConfig {
    pub seed: u64,
    pub density: f32,
    pub magnitude_range: (f32, f32),
    pub color_temp_range: (f32, f32),
}

impl Default for StarfieldConfig {
    fn default() -> Self {
        Self {
            seed: 0,
            density: 1e-4,
            magnitude_range: (2.0, 8.0),
            color_temp_range: (2000.0, 10000.0),
        }
    }
}

impl From<&Starfield> for StarfieldConfig {
    fn from(s: &Starfield) -> Self {
        Self {
            seed: s.seed,
            density: s.density,
            magnitude_range: s.magnitude_range,
            color_temp_range: match s.color_distribution {
                crate::scene::ColorDistribution::Blackbody { temp_range_k } => temp_range_k,
                crate::scene::ColorDistribution::Uniform => (2000.0, 10000.0),
            },
        }
    }
}

/// Shade a ray that hit the starfield (escaped to infinity).
/// Kept for potential future use; uses internal deterministic RNG.
#[allow(dead_code)]
pub fn shade_starfield(
    ray: Ray,
    config: &StarfieldConfig,
    time: f32,
    _rng: &mut dyn rand::RngCore,
) -> Pixel {
    // Deterministic hash from ray direction
    let seed = hash_direction(ray.direction) ^ config.seed as u32;
    // Use a simple LCG for per-ray RNG
    let mut star_rng = LcgRng::new(seed as u64);

    // Star density check
    if star_rng.next_u32() % 10000 > (config.density * 10000.0) as u32 {
        return Pixel::BLACK;
    }

    // Star color from blackbody temperature
    let temp = config.color_temp_range.0
        + (star_rng.next_f32() * (config.color_temp_range.1 - config.color_temp_range.0));
    let (r, g, b) = crate::physics::blackbody_to_rgb(temp);

    // Twinkling
    let twinkle = (time * 2.0 + star_rng.next_f32() * 0.01).sin() * 0.3 + 0.7;

    // Magnitude-based brightness (Pogson's formula)
    let mag = config.magnitude_range.0
        + star_rng.next_f32() * (config.magnitude_range.1 - config.magnitude_range.0);
    let brightness = 10.0_f32.powf(-mag / 2.5);

    Pixel::new(r, g, b) * brightness * twinkle
}

/// Simple LCG RNG for deterministic star generation.
struct LcgRng {
    state: u64,
}

impl LcgRng {
    fn new(seed: u64) -> Self {
        Self {
            state: seed.wrapping_add(1),
        }
    }

    fn next_u32(&mut self) -> u32 {
        self.state = self
            .state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.state >> 32) as u32
    }

    fn next_f32(&mut self) -> f32 {
        self.next_u32() as f32 / u32::MAX as f32
    }
}

/// Hash a direction vector to a seed.
fn hash_direction(dir: Vec3) -> u32 {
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
