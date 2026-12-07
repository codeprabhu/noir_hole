use crate::math::{Ray, Vec3};
use crate::physics::metric::{PhysicsParams, SchwarzschildMetric};

/// Configuration for geodesic integration.
#[derive(Clone, Copy, Debug)]
pub struct GeodesicConfig {
    /// Hard ceiling on integration steps, as a safety net.
    pub max_steps: u32,
    /// Use progress-bounded adaptive stepping.
    pub adaptive: bool,
    /// Smallest permitted affine-parameter step.
    pub min_step: f32,
    /// Largest permitted affine-parameter step.
    pub max_step: f32,
    /// Maximum angular progress (radians) per step. Smaller is more accurate
    /// where the trajectory curves hardest, i.e. near the photon sphere.
    pub max_dphi: f32,
    /// Maximum radial progress (in M) per step.
    pub max_dr: f32,
    pub error_tolerance: f32,
}

impl Default for GeodesicConfig {
    fn default() -> Self {
        Self {
            max_steps: 384,
            adaptive: true,
            min_step: 0.01,
            max_step: 0.5,
            max_dphi: 0.12,
            max_dr: 0.45,
            error_tolerance: 1e-3,
        }
    }
}

/// Result of a single geodesic integration step.
#[derive(Clone, Copy, Debug)]
pub struct GeodesicStep {
    pub position: Vec3,
    pub direction: Vec3,
    pub step_size: f32,
    pub radius: f32,
    /// Conserved energy E = (1 - 2M/r) * dt/dλ
    pub energy: f32,
    /// Conserved angular momentum L = r² * sin²θ * dφ/dλ
    pub angular_momentum: f32,
    /// Impact parameter b = L/E
    pub impact_parameter: f32,
}

/// Integrate a null geodesic using 4th-order Runge-Kutta (RK4).
///
/// Equations of motion for Schwarzschild null geodesics in Cartesian coordinates:
/// dr/dλ = p_r
/// dp_r/dλ = -∂V_eff/∂r + L²/r³ (1 - 3M/r)  [for angular motion]
///
/// We use the Hamiltonian formulation for better stability.
pub fn integrate_null_geodesic_rk4(
    ray: Ray,
    params: &PhysicsParams,
    config: &GeodesicConfig,
    mut step_callback: impl FnMut(&GeodesicStep) -> bool, // Return false to stop
) -> GeodesicResult {
    let mut position = ray.origin;
    let mut direction = ray.direction;
    let mut total_steps = 0u32;
    let mut total_length = 0.0f32;

    let metric = params.metric;
    let horizon = metric.horizon_radius();

    // Maximum path length: 100M is generous for lensing (photons can orbit multiple times)
    // but prevents infinite loops from non-escaping rays near critical orbits
    const MAX_PATH_LENGTH: f32 = 200.0;

    // Approximate conserved quantities for the legacy Cartesian integrator.
    let impact_parameter = 0.0f32;

    for _ in 0..config.max_steps {
        let radius = position.length();

        // Check termination conditions
        if radius <= horizon {
            return GeodesicResult::Captured {
                steps: total_steps,
                final_radius: radius,
                total_length,
                impact_parameter,
            };
        }

        if params.is_escaped(radius, position, direction) {
            return GeodesicResult::Escaped {
                steps: total_steps,
                final_radius: radius,
                total_length,
                impact_parameter,
                final_position: position,
                final_direction: direction,
            };
        }

        // Check integration budget
        if total_length > MAX_PATH_LENGTH {
            return GeodesicResult::MaxStepsReached {
                steps: total_steps,
                final_radius: radius,
                total_length,
            };
        }

        // Compute adaptive step size
        let step = if config.adaptive {
            compute_adaptive_step(radius, &metric, config)
        } else {
            config.max_step
        };

        // RK4 integration
        let (new_pos, new_dir) = rk4_step(position, direction, step, &metric);

        // Verify finite state
        if !is_finite_state(new_pos, new_dir) {
            return GeodesicResult::MaxStepsReached {
                steps: total_steps,
                final_radius: position.length(),
                total_length,
            };
        }

        total_steps += 1;
        total_length += step;

        let step_info = GeodesicStep {
            position,
            direction,
            step_size: step,
            radius,
            energy: 0.0,
            angular_momentum: 0.0,
            impact_parameter: 0.0,
        };

        if !step_callback(&step_info) {
            return GeodesicResult::CallbackStop {
                steps: total_steps,
                final_radius: radius,
                total_length,
            };
        }

        position = new_pos;
        direction = new_dir;
    }

    GeodesicResult::MaxStepsReached {
        steps: total_steps,
        final_radius: position.length(),
        total_length,
    }
}

/// Compute adaptive step size based on GR curvature.
///
/// Key regions:
/// - Near horizon (r < 3M): very small steps for capture accuracy
/// - Near photon sphere (r ≈ 3M): smallest steps for lensing accuracy
///   (photons orbit here, curvature is extreme)
/// - Intermediate (3M < r < 10M): moderate steps
/// - Far field (r > 10M): large steps
fn compute_adaptive_step(
    radius: f32,
    metric: &SchwarzschildMetric,
    config: &GeodesicConfig,
) -> f32 {
    let m = metric.mass;
    let horizon = 2.0 * m;
    let photon_sphere = 3.0 * m;
    let isco = 6.0 * m;

    // Distance from critical radii
    let dist_from_horizon = (radius - horizon) / m;
    let dist_from_photon = (radius - photon_sphere).abs() / m;

    let step = if dist_from_horizon < 0.25 {
        // Extremely close to horizon
        config.min_step * 0.25
    } else if dist_from_horizon < 0.5 {
        // Very close to horizon
        config.min_step * 0.5
    } else if dist_from_photon < 0.5 {
        // Near photon sphere - critical for lensing and photon ring
        // Extremely small steps here for stability
        config.min_step
    } else if dist_from_photon < 1.5 {
        // Approaching photon sphere
        config.min_step + (config.max_step - config.min_step) * 0.05
    } else if radius < isco * 1.5 {
        // Inside ISCO region - significant bending
        config.max_step * 0.15
    } else if radius < 10.0 * m {
        // Weak field, moderate curvature
        config.max_step * 0.4
    } else {
        // Weak field
        config.max_step
    };

    // Ensure step is within bounds and finite
    step.clamp(config.min_step, config.max_step)
}

/// Check if position and direction have finite components.
fn is_finite_state(pos: Vec3, dir: Vec3) -> bool {
    pos.is_finite() && dir.is_finite()
}

/// Single RK4 step for null geodesic in Schwarzschild metric.
/// Uses the correct GR acceleration for photons: a = -M/r³ r + 3M/r⁴ (r·v) v
fn rk4_step(pos: Vec3, dir: Vec3, h: f32, metric: &SchwarzschildMetric) -> (Vec3, Vec3) {
    let m = metric.mass;
    let horizon = metric.horizon_radius();
    let r = pos.length().max(horizon + 1e-6);

    // GR acceleration for photon in Schwarzschild:
    // a = -M/r³ r + 3M/r⁴ (r·v) v
    let r3 = r * r * r;
    let r4 = r3 * r;
    let r_dot_v = pos.dot(dir);
    let gravity_accel = -pos * (m / r3) + dir * (3.0 * m * r_dot_v / r4);

    // RK4 for: dp/dλ = gravity_accel, dr/dλ = p
    let k1v = gravity_accel;
    let k1p = dir;

    let pos2 = pos + k1p * (h * 0.5);
    let dir2 = (dir + k1v * (h * 0.5)).normalized();
    let r2 = pos2.length().max(horizon + 1e-6);
    let r2_3 = r2 * r2 * r2;
    let r2_4 = r2_3 * r2;
    let r2_dot_v2 = pos2.dot(dir2);
    let k2v = -pos2 * (m / r2_3) + dir2 * (3.0 * m * r2_dot_v2 / r2_4);
    let k2p = dir2;

    let pos3 = pos + k2p * (h * 0.5);
    let dir3 = (dir + k2v * (h * 0.5)).normalized();
    let r3 = pos3.length().max(horizon + 1e-6);
    let r3_3 = r3 * r3 * r3;
    let r3_4 = r3_3 * r3;
    let r3_dot_v3 = pos3.dot(dir3);
    let k3v = -pos3 * (m / r3_3) + dir3 * (3.0 * m * r3_dot_v3 / r3_4);
    let k3p = dir3;

    let pos4 = pos + k3p * h;
    let dir4 = (dir + k3v * h).normalized();
    let r4 = pos4.length().max(horizon + 1e-6);
    let r4_3 = r4 * r4 * r4;
    let r4_4 = r4_3 * r4;
    let r4_dot_v4 = pos4.dot(dir4);
    let k4v = -pos4 * (m / r4_3) + dir4 * (3.0 * m * r4_dot_v4 / r4_4);
    let k4p = dir4;

    let new_pos = pos + (k1p + k2p * 2.0 + k3p * 2.0 + k4p) * (h / 6.0);
    let new_dir = (dir + (k1v + k2v * 2.0 + k3v * 2.0 + k4v) * (h / 6.0)).normalized();

    (new_pos, new_dir)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GeodesicResult {
    /// Ray captured by black hole (crossed horizon)
    Captured {
        steps: u32,
        final_radius: f32,
        total_length: f32,
        impact_parameter: f32,
    },
    /// Ray escaped to infinity
    Escaped {
        steps: u32,
        final_radius: f32,
        total_length: f32,
        impact_parameter: f32,
        /// World position at escape.
        final_position: Vec3,
        /// Propagation direction at escape. This is the gravitationally
        /// bent direction, so background lookup is lensed correctly.
        final_direction: Vec3,
    },
    /// Ray crossed the accretion disk plane (y=0)
    DiskCrossing {
        steps: u32,
        radius: f32,
        total_length: f32,
        position: Vec3,
        direction: Vec3,
        impact_parameter: f32,
        /// Which crossing (0=first, 1=second, etc.)
        crossing_index: u32,
    },
    /// Integration stopped by callback
    CallbackStop {
        steps: u32,
        final_radius: f32,
        total_length: f32,
    },
    /// Maximum steps reached
    MaxStepsReached {
        steps: u32,
        final_radius: f32,
        total_length: f32,
    },
}

/// A single crossing of the accretion-disk plane (y = 0) by a light ray.
///
/// Gravitational lensing lets one ray cross the plane several times: the
/// first is the direct image of the near side of the disk, later ones are the
/// lensed images of the far side that form the arcs above and below the
/// shadow and, near the critical impact parameter, the photon ring.
#[derive(Clone, Copy, Debug)]
pub struct DiskCrossing {
    /// Spherical radius of the crossing point.
    pub radius: f32,
    /// World-space position of the crossing.
    pub position: Vec3,
    /// Photon propagation direction (emitter → observer) at the crossing.
    /// This is the reverse of the backward-traced ray direction.
    pub direction: Vec3,
    /// Conserved impact parameter b = L/E of the ray.
    pub impact_parameter: f32,
    /// 0 for the first crossing, 1 for the second, and so on.
    pub crossing_index: u32,
}
