use crate::error::ConfigError;

/// Camera distance bounds, in units of M (the black hole's mass).
///
/// The upper bound has to exceed the default disk outer radius (20M) so the
/// default camera is outside the disk, which is what makes the classic
/// lensed image possible at all.
pub const CAMERA_DISTANCE_MIN: f32 = 4.0;
pub const CAMERA_DISTANCE_MAX: f32 = 32.0;
use crate::renderer::cpu::compositing::ToneMapping as CompositingToneMapping;
use clap::{Parser, Subcommand, ValueEnum};
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Parser, Debug, Clone)]
#[command(name = "noir_hole", version, about = "Black hole visualization")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,

    // Global options (used when no subcommand or for 'run')
    #[arg(long, default_value_t = 0, help = "Random seed (0 = random)")]
    pub seed: u64,

    #[arg(long, default_value_t = 30, help = "Target FPS [1-120]")]
    pub fps: u32,

    #[arg(long, value_enum, default_value_t = QualityPreset::High, help = "Quality preset")]
    pub quality: QualityPreset,

    #[arg(long, value_enum, default_value_t = VisualPreset::Interstellar, help = "Visual preset")]
    pub preset: VisualPreset,

    #[arg(long, value_enum, default_value_t = GraphicsBackend::Auto, help = "Graphics backend")]
    pub graphics: GraphicsBackend,

    #[arg(long, help = "Enable debug overlay")]
    pub debug: bool,

    #[arg(long, help = "Camera distance [4-24]")]
    pub distance: Option<f32>,

    #[arg(long, help = "Camera yaw (radians)")]
    pub yaw: Option<f32>,

    #[arg(long, help = "Camera pitch (radians) [-1.45, 1.45]")]
    pub pitch: Option<f32>,

    #[arg(long, help = "Vertical FOV [10-120] degrees")]
    pub fov: Option<f32>,

    #[arg(long, help = "Black hole mass (geometric units)")]
    pub mass: Option<f32>,

    #[arg(long, help = "Disk inner radius")]
    pub disk_inner: Option<f32>,

    #[arg(long, help = "Disk outer radius")]
    pub disk_outer: Option<f32>,

    #[arg(long, value_enum, help = "Tone mapping operator")]
    pub tone_map: Option<ToneMappingCli>,

    #[arg(long, help = "Vignette strength [0-1]")]
    pub vignette: Option<f32>,

    #[arg(long, help = "Film grain strength [0-1]")]
    pub grain: Option<f32>,

    #[arg(long, help = "Disable bloom")]
    pub no_bloom: bool,

    #[arg(long, help = "Exposure multiplier (linear)")]
    pub exposure: Option<f32>,

    #[arg(long, help = "Screenshot output path")]
    pub screenshot: Option<PathBuf>,

    #[arg(long, help = "Config file path")]
    pub config: Option<PathBuf>,
}

#[derive(Subcommand, Debug, Clone)]
pub enum Commands {
    /// Run interactive terminal visualization
    Run,
    /// Render a single frame to PNG file
    Render {
        #[arg(long, default_value_t = 1920, help = "Image width")]
        width: u32,
        #[arg(long, default_value_t = 1080, help = "Image height")]
        height: u32,
        #[arg(long, help = "Output PNG path")]
        output: PathBuf,
        #[arg(long, default_value_t = 0, help = "Random seed (0 = random)")]
        seed: u64,
        #[arg(long, value_enum, default_value_t = QualityPreset::High, help = "Quality preset")]
        quality: QualityPreset,
        #[arg(long, value_enum, default_value_t = VisualPreset::Interstellar, help = "Visual preset")]
        preset: VisualPreset,
        #[arg(long, help = "Camera distance [4-24]")]
        distance: Option<f32>,
        #[arg(long, help = "Camera yaw (radians)")]
        yaw: Option<f32>,
        #[arg(long, help = "Camera pitch (radians) [-1.45, 1.45]")]
        pitch: Option<f32>,
        #[arg(long, help = "Vertical FOV [10-120] degrees")]
        fov: Option<f32>,
        #[arg(long, help = "Black hole mass (geometric units)")]
        mass: Option<f32>,
        #[arg(long, help = "Disk inner radius")]
        disk_inner: Option<f32>,
        #[arg(long, help = "Disk outer radius")]
        disk_outer: Option<f32>,
        #[arg(long, value_enum, default_value_t = ToneMappingCli::Aces, help = "Tone mapping operator")]
        tone_map: ToneMappingCli,
        #[arg(long, default_value_t = 0.3, help = "Vignette strength [0-1]")]
        vignette: f32,
        #[arg(long, default_value_t = 0.0, help = "Film grain strength [0-1]")]
        grain: f32,
        #[arg(long, help = "Disable bloom")]
        no_bloom: bool,
        #[arg(long, default_value_t = 0.30, help = "Bloom strength [0-2]")]
        bloom_strength: f32,
        #[arg(
            long,
            default_value_t = 1.0,
            help = "Bloom threshold (linear radiance)"
        )]
        bloom_threshold: f32,
        #[arg(long, default_value_t = 1.2, help = "Exposure multiplier (linear)")]
        exposure: f32,
        #[arg(
            long,
            help = "Enable debug layers (background, shadow, disk, lensing, shading, final)"
        )]
        debug_layers: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QualityPreset {
    Low,
    Medium,
    High,
    Ultra,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VisualPreset {
    Default,
    Interstellar,
    Scientific,
    HighContrast,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GraphicsBackend {
    Auto,
    Cpu,
    Kitty,
    Sixel,
    Wgpu,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToneMappingCli {
    None,
    Reinhard,
    Aces,
    AgX,
}

impl From<ToneMappingCli> for CompositingToneMapping {
    fn from(t: ToneMappingCli) -> Self {
        match t {
            ToneMappingCli::None => CompositingToneMapping::None,
            ToneMappingCli::Reinhard => CompositingToneMapping::Reinhard,
            ToneMappingCli::Aces => CompositingToneMapping::Aces,
            ToneMappingCli::AgX => CompositingToneMapping::AgX,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CameraConfig {
    pub distance: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub vertical_fov_deg: f32,
}

impl Default for CameraConfig {
    /// The default view is the one the renderer is tuned for: far enough
    /// outside the disk (outer radius 20M) to see it whole, inclined about
    /// 9 degrees so the lensed rear side is visible without the near side
    /// swallowing the lower shadow, and with a narrow enough field of view
    /// that the shadow is the clear focal point.
    fn default() -> Self {
        Self {
            distance: 24.0,
            yaw: 0.0,
            pitch: 0.32,
            vertical_fov_deg: 45.0,
        }
    }
}

impl CameraConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if !(CAMERA_DISTANCE_MIN..=CAMERA_DISTANCE_MAX).contains(&self.distance) {
            return Err(ConfigError::CameraDistanceOutOfRange(self.distance));
        }
        if !(-1.45..=1.45).contains(&self.pitch) {
            return Err(ConfigError::CameraPitchOutOfRange(self.pitch));
        }
        if !(10.0..=120.0).contains(&self.vertical_fov_deg) {
            return Err(ConfigError::CameraFovOutOfRange(self.vertical_fov_deg));
        }
        if !self.yaw.is_finite() {
            return Err(ConfigError::CameraYawNonFinite(self.yaw));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct PhysicsConfig {
    pub mass_m: f32,
    pub horizon_radius: f32,
    pub isco_radius: f32,
    pub disk_inner_radius: f32,
    pub disk_outer_radius: f32,
    pub photon_sphere_radius: f32,
}

impl PhysicsConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.mass_m <= 0.0 || !self.mass_m.is_finite() {
            return Err(ConfigError::MassNonPositive(self.mass_m));
        }

        let expected_horizon = 2.0 * self.mass_m;
        if (self.horizon_radius - expected_horizon).abs() > 1e-4 {
            return Err(ConfigError::HorizonRadiusMismatch {
                expected: expected_horizon,
                actual: self.horizon_radius,
            });
        }

        let expected_isco = 6.0 * self.mass_m;
        if (self.isco_radius - expected_isco).abs() > 1e-4 {
            return Err(ConfigError::IscoRadiusMismatch {
                expected: expected_isco,
                actual: self.isco_radius,
            });
        }

        let expected_photon = 3.0 * self.mass_m;
        if (self.photon_sphere_radius - expected_photon).abs() > 1e-4 {
            return Err(ConfigError::PhotonSphereRadiusMismatch {
                expected: expected_photon,
                actual: self.photon_sphere_radius,
            });
        }

        if self.disk_inner_radius < self.horizon_radius {
            return Err(ConfigError::DiskInnerInsideHorizon {
                inner: self.disk_inner_radius,
                horizon: self.horizon_radius,
            });
        }

        if self.disk_inner_radius >= self.disk_outer_radius {
            return Err(ConfigError::DiskInnerNotLessThanOuter {
                inner: self.disk_inner_radius,
                outer: self.disk_outer_radius,
            });
        }

        Ok(())
    }

    pub fn from_mass(mass_m: f32) -> Result<Self, ConfigError> {
        if mass_m <= 0.0 || !mass_m.is_finite() {
            return Err(ConfigError::MassNonPositive(mass_m));
        }
        Ok(Self {
            mass_m,
            horizon_radius: 2.0 * mass_m,
            isco_radius: 6.0 * mass_m,
            // The inner edge sits just outside the ISCO (6M) so the shadow is
            // not swallowed by the near side of the disk, and the outer edge
            // far enough out that the disk wraps the frame.
            disk_inner_radius: 10.0 * mass_m,
            disk_outer_radius: 18.0 * mass_m,
            photon_sphere_radius: 3.0 * mass_m,
        })
    }
}

impl Default for PhysicsConfig {
    fn default() -> Self {
        Self::from_mass(1.0).expect("default mass valid")
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RenderingConfig {
    pub max_ray_steps: u32,
    pub adaptive_steps: bool,
    pub tone_mapping: CompositingToneMapping,
    pub vignette_strength: f32,
    pub film_grain_strength: f32,
    /// Post-processing controls, individually switchable so each stage can be
    /// inspected or disabled on its own.
    pub bloom_enabled: bool,
    pub bloom_strength: f32,
    pub bloom_threshold: f32,
    pub exposure: f32,
}

impl RenderingConfig {
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.max_ray_steps == 0 {
            return Err(ConfigError::MaxRayStepsZero);
        }
        if !(0.0..=1.0).contains(&self.vignette_strength) {
            return Err(ConfigError::VignetteOutOfRange(self.vignette_strength));
        }
        if !(0.0..=1.0).contains(&self.film_grain_strength) {
            return Err(ConfigError::FilmGrainOutOfRange(self.film_grain_strength));
        }
        Ok(())
    }
}

impl Default for RenderingConfig {
    fn default() -> Self {
        Self {
            max_ray_steps: 512,
            adaptive_steps: true,
            tone_mapping: CompositingToneMapping::Aces,
            vignette_strength: 0.12,
            film_grain_strength: 0.0,
            bloom_enabled: true,
            bloom_strength: 0.30,
            bloom_threshold: 1.0,
            exposure: 1.4,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ConfigFile {
    pub seed: Option<u64>,
    pub target_fps: Option<u32>,
    pub quality: Option<QualityPreset>,
    pub preset: Option<VisualPreset>,
    pub graphics_backend: Option<GraphicsBackend>,
    pub debug: Option<bool>,
    pub camera: Option<CameraConfig>,
    pub physics: Option<PhysicsConfig>,
    pub rendering: Option<RenderingConfig>,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub seed: u64,
    pub target_fps: u32,
    pub quality: QualityPreset,
    pub preset: VisualPreset,
    pub graphics_backend: GraphicsBackend,
    pub debug: bool,
    pub camera: CameraConfig,
    pub physics: PhysicsConfig,
    pub rendering: RenderingConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            seed: 0,
            target_fps: 30,
            quality: QualityPreset::High,
            preset: VisualPreset::Interstellar,
            graphics_backend: GraphicsBackend::Auto,
            debug: false,
            camera: CameraConfig::default(),
            physics: PhysicsConfig::default(),
            rendering: RenderingConfig::default(),
        }
    }
}

impl Config {
    /// Load configuration for interactive run mode.
    pub fn load() -> Result<Self, ConfigError> {
        let cli = Cli::parse();

        // If a subcommand is provided, delegate to it
        if let Some(cmd) = &cli.command {
            match cmd {
                Commands::Run => {
                    // Run with global options
                }
                Commands::Render { .. } => {
                    // Render command handled separately via load_render_config()
                    return Err(ConfigError::InvalidConfig(
                        "Use load_render_config() for render subcommand".into(),
                    ));
                }
            }
        }

        // Load config file
        let config_file = if let Some(path) = cli.config {
            let content = std::fs::read_to_string(&path)?;
            toml::from_str(&content)?
        } else {
            // Try default locations
            let default_paths: Vec<Option<PathBuf>> = vec![
                dirs::config_dir().map(|p| p.join("noir_hole/config.toml")),
                Some(PathBuf::from("config.toml")),
            ];

            let mut file_config = ConfigFile::default();
            for path in default_paths.into_iter().flatten() {
                if path.exists() {
                    let content = std::fs::read_to_string(&path)?;
                    file_config = toml::from_str(&content)?;
                    break;
                }
            }
            file_config
        };

        // Merge: CLI > File > Defaults
        let seed = cli.seed;
        let target_fps = cli.fps.clamp(1, 120);
        let quality = cli.quality;
        let preset = cli.preset;
        let graphics_backend = cli.graphics;
        let debug = cli.debug;

        let camera = CameraConfig {
            distance: cli.distance.unwrap_or(
                config_file
                    .camera
                    .as_ref()
                    .map(|c| c.distance)
                    .unwrap_or(CameraConfig::default().distance),
            ),
            yaw: cli.yaw.unwrap_or(
                config_file
                    .camera
                    .as_ref()
                    .map(|c| c.yaw)
                    .unwrap_or(CameraConfig::default().yaw),
            ),
            pitch: cli.pitch.unwrap_or(
                config_file
                    .camera
                    .as_ref()
                    .map(|c| c.pitch)
                    .unwrap_or(CameraConfig::default().pitch),
            ),
            vertical_fov_deg: cli.fov.unwrap_or(
                config_file
                    .camera
                    .as_ref()
                    .map(|c| c.vertical_fov_deg)
                    .unwrap_or(CameraConfig::default().vertical_fov_deg),
            ),
        };
        camera.validate()?;

        let physics = if let Some(mass) = cli.mass {
            PhysicsConfig::from_mass(mass)?
        } else if let Some(p) = config_file.physics {
            p.validate()?;
            p
        } else {
            PhysicsConfig::default()
        };

        // Override disk radii from CLI if provided
        let physics = PhysicsConfig {
            disk_inner_radius: cli.disk_inner.unwrap_or(physics.disk_inner_radius),
            disk_outer_radius: cli.disk_outer.unwrap_or(physics.disk_outer_radius),
            ..physics
        };
        physics.validate()?;

        let rendering = RenderingConfig {
            max_ray_steps: config_file
                .rendering
                .as_ref()
                .map(|r| r.max_ray_steps)
                .unwrap_or(RenderingConfig::default().max_ray_steps),
            adaptive_steps: config_file
                .rendering
                .as_ref()
                .map(|r| r.adaptive_steps)
                .unwrap_or(RenderingConfig::default().adaptive_steps),
            tone_mapping: cli.tone_map.map(Into::into).unwrap_or(
                config_file
                    .rendering
                    .as_ref()
                    .map(|r| r.tone_mapping)
                    .unwrap_or(CompositingToneMapping::default()),
            ),
            vignette_strength: cli.vignette.unwrap_or(
                config_file
                    .rendering
                    .as_ref()
                    .map(|r| r.vignette_strength)
                    .unwrap_or(RenderingConfig::default().vignette_strength),
            ),
            film_grain_strength: cli.grain.unwrap_or(
                config_file
                    .rendering
                    .as_ref()
                    .map(|r| r.film_grain_strength)
                    .unwrap_or(RenderingConfig::default().film_grain_strength),
            ),
            bloom_enabled: !cli.no_bloom,
            bloom_strength: config_file
                .rendering
                .as_ref()
                .map(|r| r.bloom_strength)
                .unwrap_or(RenderingConfig::default().bloom_strength),
            bloom_threshold: config_file
                .rendering
                .as_ref()
                .map(|r| r.bloom_threshold)
                .unwrap_or(RenderingConfig::default().bloom_threshold),
            exposure: cli.exposure.unwrap_or(
                config_file
                    .rendering
                    .as_ref()
                    .map(|r| r.exposure)
                    .unwrap_or(RenderingConfig::default().exposure),
            ),
        };
        rendering.validate()?;

        Ok(Self {
            seed,
            target_fps,
            quality,
            preset,
            graphics_backend,
            debug,
            camera,
            physics,
            rendering,
        })
    }

    /// Load configuration for render subcommand.
    pub fn load_render_config() -> Result<(Self, RenderConfig), ConfigError> {
        let cli = Cli::parse();

        let (
            width,
            height,
            output,
            seed,
            quality,
            preset,
            distance,
            yaw,
            pitch,
            fov,
            mass,
            disk_inner,
            disk_outer,
            tone_map,
            vignette,
            grain,
            no_bloom,
            bloom_strength,
            bloom_threshold,
            exposure,
            debug_layers,
        ) = match cli.command {
            Some(Commands::Render {
                width,
                height,
                output,
                seed,
                quality,
                preset,
                distance,
                yaw,
                pitch,
                fov,
                mass,
                disk_inner,
                disk_outer,
                tone_map,
                vignette,
                grain,
                no_bloom,
                bloom_strength,
                bloom_threshold,
                exposure,
                debug_layers,
            }) => (
                width,
                height,
                output,
                seed,
                quality,
                preset,
                distance,
                yaw,
                pitch,
                fov,
                mass,
                disk_inner,
                disk_outer,
                tone_map,
                vignette,
                grain,
                no_bloom,
                bloom_strength,
                bloom_threshold,
                exposure,
                debug_layers,
            ),
            Some(Commands::Run) => {
                return Err(ConfigError::InvalidConfig(
                    "Run command does not have render config".into(),
                ));
            }
            None => {
                return Err(ConfigError::InvalidConfig(
                    "No subcommand provided; use 'render' subcommand".into(),
                ));
            }
        };

        // Load config file for any unspecified values
        let config_file = if let Some(path) = cli.config {
            let content = std::fs::read_to_string(&path)?;
            toml::from_str(&content)?
        } else {
            // Try default locations
            let default_paths: Vec<Option<PathBuf>> = vec![
                dirs::config_dir().map(|p| p.join("noir_hole/config.toml")),
                Some(PathBuf::from("config.toml")),
            ];

            let mut file_config = ConfigFile::default();
            for path in default_paths.into_iter().flatten() {
                if path.exists() {
                    let content = std::fs::read_to_string(&path)?;
                    file_config = toml::from_str(&content)?;
                    break;
                }
            }
            file_config
        };

        // Build config from render command (no file fallback for render-specific options)
        let camera = CameraConfig {
            distance: distance.unwrap_or(
                config_file
                    .camera
                    .as_ref()
                    .map(|c| c.distance)
                    .unwrap_or(CameraConfig::default().distance),
            ),
            yaw: yaw.unwrap_or(
                config_file
                    .camera
                    .as_ref()
                    .map(|c| c.yaw)
                    .unwrap_or(CameraConfig::default().yaw),
            ),
            pitch: pitch.unwrap_or(
                config_file
                    .camera
                    .as_ref()
                    .map(|c| c.pitch)
                    .unwrap_or(CameraConfig::default().pitch),
            ),
            vertical_fov_deg: fov.unwrap_or(
                config_file
                    .camera
                    .as_ref()
                    .map(|c| c.vertical_fov_deg)
                    .unwrap_or(CameraConfig::default().vertical_fov_deg),
            ),
        };
        camera.validate()?;

        let physics = if let Some(mass) = mass {
            PhysicsConfig::from_mass(mass)?
        } else if let Some(p) = config_file.physics {
            p.validate()?;
            p
        } else {
            PhysicsConfig::default()
        };

        let physics = PhysicsConfig {
            disk_inner_radius: disk_inner.unwrap_or(physics.disk_inner_radius),
            disk_outer_radius: disk_outer.unwrap_or(physics.disk_outer_radius),
            ..physics
        };
        physics.validate()?;

        let rendering = RenderingConfig {
            max_ray_steps: config_file
                .rendering
                .as_ref()
                .map(|r| r.max_ray_steps)
                .unwrap_or(RenderingConfig::default().max_ray_steps),
            adaptive_steps: config_file
                .rendering
                .as_ref()
                .map(|r| r.adaptive_steps)
                .unwrap_or(RenderingConfig::default().adaptive_steps),
            tone_mapping: tone_map.into(),
            vignette_strength: vignette.clamp(0.0, 1.0),
            film_grain_strength: grain.clamp(0.0, 1.0),
            bloom_enabled: !no_bloom,
            bloom_strength: bloom_strength.clamp(0.0, 4.0),
            bloom_threshold: bloom_threshold.max(0.0),
            exposure: exposure.max(0.0),
        };
        rendering.validate()?;

        let config = Self {
            seed,
            target_fps: 30, // Not used for single frame
            quality,
            preset,
            graphics_backend: GraphicsBackend::Cpu,
            debug: false,
            camera,
            physics,
            rendering,
        };

        let render_config = RenderConfig {
            width,
            height,
            output,
            debug_layers,
            bloom_enabled: config.rendering.bloom_enabled,
            bloom_strength: config.rendering.bloom_strength,
            bloom_threshold: config.rendering.bloom_threshold,
            exposure: config.rendering.exposure,
        };

        Ok((config, render_config))
    }
}

/// Configuration specific to the render subcommand.
#[derive(Debug, Clone)]
pub struct RenderConfig {
    pub width: u32,
    pub height: u32,
    pub output: PathBuf,
    pub debug_layers: bool,
    // Per-stage post-processing controls; each can be disabled on its own.
    pub bloom_enabled: bool,
    pub bloom_strength: f32,
    pub bloom_threshold: f32,
    pub exposure: f32,
}
