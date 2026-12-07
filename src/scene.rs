#[derive(Debug, Clone)]
pub struct Scene {
    pub black_hole: BlackHole,
    pub accretion_disk: AccretionDisk,
    pub starfield: Starfield,
}

#[derive(Debug, Clone)]
pub struct BlackHole {
    pub mass: f32,
    pub horizon_radius: f32,
    pub photon_sphere_radius: f32,
}

#[derive(Debug, Clone)]
pub struct AccretionDisk {
    pub inner_radius: f32,
    pub outer_radius: f32,
    pub temperature_profile: TemperatureProfile,
    pub emissivity_profile: EmissivityProfile,
    pub rotation_velocity: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TemperatureProfile {
    ShakuraSunyaev, // Full Shakura-Sunyaev with inner boundary
    PowerLaw { exponent: f32 },
    Isothermal { temp_k: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EmissivityProfile {
    PowerLaw { exponent: f32 },
    Constant,
}

#[derive(Debug, Clone)]
pub struct Starfield {
    pub seed: u64,
    pub density: f32,
    pub magnitude_range: (f32, f32),
    pub color_distribution: ColorDistribution,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ColorDistribution {
    Blackbody { temp_range_k: (f32, f32) },
    Uniform,
}

impl Scene {
    pub fn from_config(config: &crate::Config) -> Self {
        let physics = &config.physics;
        let preset = config.preset;

        let (temp_profile, emiss_profile) = match preset {
            crate::config::VisualPreset::Scientific => (
                TemperatureProfile::ShakuraSunyaev,
                EmissivityProfile::PowerLaw { exponent: -2.0 },
            ),
            crate::config::VisualPreset::Interstellar => (
                TemperatureProfile::ShakuraSunyaev,
                EmissivityProfile::PowerLaw { exponent: -2.0 },
            ),
            _ => (
                TemperatureProfile::ShakuraSunyaev,
                EmissivityProfile::PowerLaw { exponent: -2.0 },
            ),
        };

        Self {
            black_hole: BlackHole {
                mass: physics.mass_m,
                horizon_radius: physics.horizon_radius,
                photon_sphere_radius: physics.photon_sphere_radius,
            },
            accretion_disk: AccretionDisk {
                inner_radius: physics.disk_inner_radius,
                outer_radius: physics.disk_outer_radius,
                temperature_profile: temp_profile,
                emissivity_profile: emiss_profile,
                rotation_velocity: 0.5,
            },
            starfield: Starfield {
                seed: config.seed,
                // Fraction of directions that contain a star. High enough to
                // read as a sky, low enough that the black hole still dominates.
                density: 0.035,
                // Apparent magnitude range; the renderer weights the draw
                // toward the faint end, so this spans "obvious" to "subliminal".
                magnitude_range: (1.0, 7.0),
                color_distribution: ColorDistribution::Blackbody {
                    // Cool red giants through solar-type to hot blue stars.
                    temp_range_k: (2200.0, 12_000.0),
                },
            },
        }
    }

    pub fn validate(&self) -> Result<(), crate::error::SceneError> {
        self.black_hole.validate()?;
        self.accretion_disk.validate()?;
        self.starfield.validate()?;
        Ok(())
    }
}

impl BlackHole {
    fn validate(&self) -> Result<(), crate::error::SceneError> {
        if self.mass <= 0.0 {
            return Err(crate::error::SceneError::NonPositiveMass);
        }
        if (self.horizon_radius - 2.0 * self.mass).abs() > 1e-4 {
            return Err(crate::error::SceneError::HorizonMismatch);
        }
        if (self.photon_sphere_radius - 3.0 * self.mass).abs() > 1e-4 {
            return Err(crate::error::SceneError::PhotonSphereMismatch);
        }
        Ok(())
    }
}

impl AccretionDisk {
    fn validate(&self) -> Result<(), crate::error::SceneError> {
        if self.inner_radius >= self.outer_radius {
            return Err(crate::error::SceneError::DiskInnerNotLessThanOuter);
        }
        if self.inner_radius < 0.0 {
            return Err(crate::error::SceneError::NegativeDiskRadius);
        }
        Ok(())
    }
}

impl Starfield {
    fn validate(&self) -> Result<(), crate::error::SceneError> {
        if self.density <= 0.0 {
            return Err(crate::error::SceneError::NonPositiveStarDensity);
        }
        if self.magnitude_range.0 >= self.magnitude_range.1 {
            return Err(crate::error::SceneError::InvalidMagnitudeRange);
        }
        Ok(())
    }
}
