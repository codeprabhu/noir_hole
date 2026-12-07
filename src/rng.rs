use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha12Rng;

/// Deterministic RNG streams for rendering subsystems.
/// Each stream is derived from the master seed to ensure reproducibility
/// and independence between subsystems.
#[derive(Clone)]
pub struct RngStreams {
    /// Master RNG for general use
    master: ChaCha12Rng,
    /// Starfield RNG stream
    starfield: ChaCha12Rng,
    /// Disk turbulence RNG stream
    disk_turbulence: ChaCha12Rng,
    /// Film grain RNG stream (not used - grain uses deterministic per-pixel RNG)
    grain: ChaCha12Rng,
}

impl RngStreams {
    /// Create new RNG streams from a master seed.
    /// If seed is 0, use a random seed from system entropy.
    pub fn new(seed: u64) -> Self {
        let master_seed = if seed == 0 {
            rand::random::<u64>()
        } else {
            seed
        };

        // Derive independent streams using splitmix64
        let starfield_seed = splitmix64(master_seed);
        let disk_seed = splitmix64(starfield_seed);
        let grain_seed = splitmix64(disk_seed);

        Self {
            master: ChaCha12Rng::seed_from_u64(master_seed),
            starfield: ChaCha12Rng::seed_from_u64(starfield_seed),
            disk_turbulence: ChaCha12Rng::seed_from_u64(disk_seed),
            grain: ChaCha12Rng::seed_from_u64(grain_seed),
        }
    }

    /// Get mutable reference to master RNG
    pub fn master(&mut self) -> &mut dyn RngCore {
        &mut self.master
    }

    /// Get mutable reference to master RNG (alias for render module)
    pub fn master_stream(&mut self) -> &mut dyn RngCore {
        &mut self.master
    }

    /// Get mutable reference to starfield RNG
    pub fn starfield(&mut self) -> &mut dyn RngCore {
        &mut self.starfield
    }

    /// Get mutable reference to disk turbulence RNG
    pub fn disk_turbulence(&mut self) -> &mut dyn RngCore {
        &mut self.disk_turbulence
    }

    /// Get mutable reference to grain RNG
    pub fn grain(&mut self) -> &mut dyn RngCore {
        &mut self.grain
    }
}

/// SplitMix64 - fast 64-bit hash for seed derivation
fn splitmix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e3779b97f4a7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

/// Simple LCG for lightweight per-pixel/per-ray deterministic randomness
#[derive(Clone, Copy)]
pub struct LcgRng {
    state: u64,
}

impl LcgRng {
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed.wrapping_add(1),
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self
            .state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.state
    }

    pub fn next_u32(&mut self) -> u32 {
        self.state = self
            .state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.state >> 32) as u32
    }

    pub fn next_f32(&mut self) -> f32 {
        self.next_u32() as f32 / u32::MAX as f32
    }
}

/// Hash a 3D direction vector to a 32-bit seed for deterministic per-ray randomness
pub fn hash_direction(dir: crate::math::Vec3) -> u32 {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_streams_deterministic() {
        let mut streams1 = RngStreams::new(42);
        let mut streams2 = RngStreams::new(42);

        // Collect some values from each stream
        let mut vals1_master = [0u64; 10];
        let mut vals2_master = [0u64; 10];
        let mut vals1_star = [0u64; 10];
        let mut vals2_star = [0u64; 10];
        let mut vals1_disk = [0u64; 10];
        let mut vals2_disk = [0u64; 10];

        for i in 0..10 {
            vals1_master[i] = streams1.master().next_u64();
            vals2_master[i] = streams2.master().next_u64();
            vals1_star[i] = streams1.starfield().next_u64();
            vals2_star[i] = streams2.starfield().next_u64();
            vals1_disk[i] = streams1.disk_turbulence().next_u64();
            vals2_disk[i] = streams2.disk_turbulence().next_u64();
        }

        assert_eq!(vals1_master, vals2_master);
        assert_eq!(vals1_star, vals2_star);
        assert_eq!(vals1_disk, vals2_disk);

        // Different streams should produce different values
        assert_ne!(vals1_master, vals1_star);
        assert_ne!(vals1_master, vals1_disk);
        assert_ne!(vals1_star, vals1_disk);
    }

    #[test]
    fn rng_streams_different_seeds() {
        let mut streams1 = RngStreams::new(42);
        let mut streams2 = RngStreams::new(43);

        let mut vals1 = [0u64; 5];
        let mut vals2 = [0u64; 5];

        for i in 0..5 {
            vals1[i] = streams1.master().next_u64();
            vals2[i] = streams2.master().next_u64();
        }

        assert_ne!(vals1, vals2);
    }

    #[test]
    fn lcg_rng_deterministic() {
        let mut rng1 = LcgRng::new(12345);
        let mut rng2 = LcgRng::new(12345);

        for _ in 0..100 {
            assert_eq!(rng1.next_u32(), rng2.next_u32());
            assert_eq!(rng1.next_f32(), rng2.next_f32());
        }
    }

    #[test]
    fn lcg_rng_different_seeds() {
        let mut rng1 = LcgRng::new(12345);
        let mut rng2 = LcgRng::new(12346);

        let mut diff = false;
        for _ in 0..100 {
            if rng1.next_u32() != rng2.next_u32() {
                diff = true;
                break;
            }
        }
        assert!(diff);
    }

    #[test]
    fn hash_direction_deterministic() {
        let dir = crate::math::Vec3::new(0.5, -0.3, 0.8);
        let h1 = hash_direction(dir);
        let h2 = hash_direction(dir);
        assert_eq!(h1, h2);
    }

    #[test]
    fn hash_direction_different_inputs() {
        let dir1 = crate::math::Vec3::new(0.5, -0.3, 0.8);
        let dir2 = crate::math::Vec3::new(0.6, -0.3, 0.8);
        let h1 = hash_direction(dir1);
        let h2 = hash_direction(dir2);
        assert_ne!(h1, h2);
    }
}
