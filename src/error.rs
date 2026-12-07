use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("CLI argument error: {0}")]
    Cli(#[from] clap::Error),

    #[error("Config file error: {0}")]
    ConfigFile(#[from] toml::de::Error),

    #[error("Config file I/O error: {0}")]
    ConfigIo(#[from] std::io::Error),

    #[error("Camera distance {0} out of range [4.0, 24.0]")]
    CameraDistanceOutOfRange(f32),

    #[error("Camera pitch {0} out of range [-1.45, 1.45] radians")]
    CameraPitchOutOfRange(f32),

    #[error("Camera FOV {0} out of range [10.0, 120.0] degrees")]
    CameraFovOutOfRange(f32),

    #[error("Camera yaw is non-finite: {0}")]
    CameraYawNonFinite(f32),

    #[error("Mass {0} must be positive and finite")]
    MassNonPositive(f32),

    #[error("Horizon radius mismatch: expected {expected}, got {actual}")]
    HorizonRadiusMismatch { expected: f32, actual: f32 },

    #[error("ISCO radius mismatch: expected {expected}, got {actual}")]
    IscoRadiusMismatch { expected: f32, actual: f32 },

    #[error("Photon sphere radius mismatch: expected {expected}, got {actual}")]
    PhotonSphereRadiusMismatch { expected: f32, actual: f32 },

    #[error("Disk inner radius {inner} inside horizon {horizon}")]
    DiskInnerInsideHorizon { inner: f32, horizon: f32 },

    #[error("Disk inner radius {inner} not less than outer radius {outer}")]
    DiskInnerNotLessThanOuter { inner: f32, outer: f32 },

    #[error("Max ray steps must be > 0")]
    MaxRayStepsZero,

    #[error("Vignette strength {0} out of range [0.0, 1.0]")]
    VignetteOutOfRange(f32),

    #[error("Film grain strength {0} out of range [0.0, 1.0]")]
    FilmGrainOutOfRange(f32),

    #[error("Non-finite value in config: {0}")]
    NonFinite(String),

    #[error("Invalid config: {0}")]
    InvalidConfig(String),
}

#[derive(Debug, Error)]
pub enum SceneError {
    #[error("Black hole mass must be positive")]
    NonPositiveMass,

    #[error("Horizon radius mismatch: expected 2*mass")]
    HorizonMismatch,

    #[error("Photon sphere radius mismatch: expected 3*mass")]
    PhotonSphereMismatch,

    #[error("Disk inner radius not less than outer radius")]
    DiskInnerNotLessThanOuter,

    #[error("Negative disk radius")]
    NegativeDiskRadius,

    #[error("Star density must be positive")]
    NonPositiveStarDensity,

    #[error("Invalid magnitude range: min >= max")]
    InvalidMagnitudeRange,
}

#[derive(Debug, Error)]
pub enum RenderError {
    #[error("Frame buffer dimensions must be positive")]
    InvalidDimensions,

    #[error("Backend not initialized")]
    BackendNotInitialized,

    #[error("Terminal error: {0}")]
    Terminal(#[from] std::io::Error),

    #[error("GPU error: {0}")]
    Gpu(String),

    #[error("Scene error: {0}")]
    Scene(#[from] SceneError),

    #[error("Image error: {0}")]
    Image(#[from] image::ImageError),
}

#[derive(Debug, Error)]
pub enum TerminalError {
    #[error("Terminal setup failed: {0}")]
    Setup(std::io::Error),

    #[error("Terminal size query failed: {0}")]
    SizeQuery(std::io::Error),

    #[error("Raw mode enable failed: {0}")]
    RawMode(std::io::Error),
}

impl From<std::io::Error> for TerminalError {
    fn from(e: std::io::Error) -> Self {
        TerminalError::Setup(e)
    }
}

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Config error: {0}")]
    Config(#[from] ConfigError),

    #[error("Scene error: {0}")]
    Scene(#[from] SceneError),

    #[error("Render error: {0}")]
    Render(#[from] RenderError),

    #[error("Terminal error: {0}")]
    Terminal(#[from] TerminalError),

    #[error("Input error: {0}")]
    Input(#[from] std::io::Error),

    #[error("Signal error: {0}")]
    Signal(String),
}
