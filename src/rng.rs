use rand::{RngCore, SeedableRng};

/// Minimal deterministic RNG used where a value has to come from a seed rather
/// than from geometry: currently only the film grain.
///
/// Grain has to be independent per pixel and per frame, but must not depend on
/// the scene, so it keeps its own stream rather than deriving from the render
/// seed. Everything else in the renderer (starfield, plasma turbulence, spiral
/// waves) is a pure function of world-space position, which is what makes the
/// image stable as the camera moves and reproducible from the seed alone.
#[derive(Clone)]
pub struct RngStreams {
    master: rand_chacha::ChaCha12Rng,
}

impl RngStreams {
    /// Create the RNG streams from a seed. A seed of 0 is drawn from system
    /// entropy so an unscored render is not accidentally reproducible.
    pub fn new(seed: u64) -> Self {
        let master_seed = if seed == 0 {
            rand::random::<u64>()
        } else {
            seed
        };
        Self {
            master: rand_chacha::ChaCha12Rng::seed_from_u64(master_seed),
        }
    }

    /// The single stream handed to backends.
    pub fn master(&mut self) -> &mut dyn RngCore {
        &mut self.master
    }
}

/// Lightweight per-sample RNG for deterministic procedural generation.
///
/// A plain 64-bit LCG: fast, and good enough when the values feed a hash or a
/// probability test rather than a statistical simulation.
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
