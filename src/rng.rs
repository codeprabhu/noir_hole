/// Small deterministic RNG used where a value has to come from a seed rather
/// than from geometry: currently the film grain.
///
/// The starfield and the disk structure are pure functions of world-space
/// position, so they need no RNG at all and are reproducible from the render
/// seed alone, which lives on the scene.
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

    pub fn next_u32(&mut self) -> u32 {
        self.state = self
            .state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.state as u32
    }

    pub fn next_f32(&mut self) -> f32 {
        self.next_u32() as f32 / u32::MAX as f32
    }
}
