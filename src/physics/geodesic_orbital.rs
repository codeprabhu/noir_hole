use crate::math::{Ray, Vec3};
use crate::physics::geodesic::{GeodesicConfig, GeodesicResult, GeodesicStep};
use crate::physics::metric::{PhysicsParams, SchwarzschildMetric};

/// Orbital-plane basis for a null geodesic in Schwarzschild.
///
/// Every geodesic in Schwarzschild lies in a plane through the centre of the
/// black hole (spherical symmetry). We construct an orthonormal basis
/// (e1, e2) spanning that plane, plus the conserved impact parameter b.
#[derive(Clone, Copy, Debug)]
pub struct OrbitalPlane {
    /// Radial basis vector at the ray start (points from BH to camera).
    pub e1: Vec3,
    /// Tangential basis vector in the orbital plane at the ray start.
    pub e2: Vec3,
    /// Plane normal (orbital angular momentum direction).
    pub normal: Vec3,
    /// Impact parameter b = L/E, with E normalised to 1 so L = b.
    pub b: f32,
    /// Radius at the ray start.
    pub r0: f32,
    /// Sign of the radial velocity at the start (+1 outgoing, -1 incoming).
    pub dr_sign: f32,
    /// Sign of the angular velocity at the start.
    pub dphi_sign: f32,
}

impl OrbitalPlane {
    /// Build the orbital plane for a camera ray.
    ///
    /// The impact parameter is b = |r0 × dir| = r0 * sin(theta), where theta
    /// is the angle between the ray direction and the radial direction, so the
    /// tangential component of the direction has magnitude b/r0 and the inward
    /// radial component has magnitude sqrt(1 - (b/r0)^2).
    pub fn from_ray(ray: Ray, metric: &SchwarzschildMetric) -> Self {
        let r0 = ray.origin.length().max(metric.horizon_radius() + 1e-6);
        let e1 = ray.origin * (1.0 / r0);
        let d = ray.direction;

        let dr0 = d.dot(e1);
        let tang_vec = d - e1 * dr0;
        let tang_len = tang_vec.length();
        let b = r0 * tang_len;

        let e2 = if tang_len > 1e-9 {
            tang_vec * (1.0 / tang_len)
        } else if e1.x.abs() < 0.9 {
            e1.cross(Vec3::X).normalized()
        } else {
            e1.cross(Vec3::Y).normalized()
        };

        Self {
            e1,
            e2,
            normal: e1.cross(e2).normalized(),
            b,
            r0,
            dr_sign: if dr0 >= 0.0 { 1.0 } else { -1.0 },
            dphi_sign: if d.dot(e2) >= 0.0 { 1.0 } else { -1.0 },
        }
    }

    /// World position from polar coordinates in the plane.
    pub fn world_position(&self, r: f32, phi: f32) -> Vec3 {
        let (s, c) = phi.sin_cos();
        self.e1 * (r * c) + self.e2 * (r * s)
    }
}

/// Radial function of a null geodesic: g(r) = 1 - V_eff(r) with E = 1.
///
/// (dr/dλ)² = g(r), where V_eff(r) = b²(1 - 2M/r) / r². g(r) is negative in
/// the forbidden region; for b above the critical value the turning point is
/// where g = 0.
#[inline]
fn radial_function(r: f32, b: f32, m: f32) -> f32 {
    let f = 1.0 - 2.0 * m / r;
    1.0 - b * b * f / (r * r)
}

/// Floor applied to g(r) when computing dr/dλ.
///
/// Without it, dr/dλ = sqrt(g) tends to zero at the turning point and r never
/// actually reaches it (it approaches asymptotically), so the sign never
/// flips and the ray crawls forever. The floor guarantees inward progress;
/// the overshoot past the turning point is then caught by the `g < 0` check
/// that flips the sign.
const G_FLOOR: f32 = 0.04;

/// Integrate a null geodesic in Schwarzschild using the exact orbital-plane
/// formulation with RK4 in the affine parameter λ.
///
/// Energy and angular momentum are conserved analytically, so the photon
/// sphere at r = 3M and the critical impact parameter b = 3√3 M (≈5.196 M)
/// emerge from the metric rather than being approximated. Rays whip around the
/// photon sphere and cross the disk plane more than once, which is where the
/// lensed arcs and the photon ring come from.
pub fn integrate_null_geodesic_orbital(
    ray: Ray,
    params: &PhysicsParams,
    config: &GeodesicConfig,
    crossings: &mut heapless::Vec<crate::physics::DiskCrossing, 4>,
    mut step_callback: impl FnMut(&GeodesicStep) -> bool,
) -> GeodesicResult {
    let metric = params.metric;
    let m = metric.mass;
    let horizon = metric.horizon_radius();

    let plane = OrbitalPlane::from_ray(ray, &metric);
    let b = plane.b;

    let mut r = plane.r0.max(horizon + 1e-6);
    let mut phi = 0.0f32;
    let mut dr_sign = plane.dr_sign;

    let mut total_steps = 0u32;
    let mut total_length = 0.0f32;

    // Hard limits to prevent runaway integration near critical orbits.
    const MAX_PATH_LENGTH: f32 = 400.0;
    // Once a ray is heading outward and past the scene it is gone. Using the
    // larger of the disk outer radius and the camera radius avoids cutting off
    // rays that are still inside the scene on their way out.
    let escape_radius = params.disk_outer_radius.max(plane.r0) + 12.0 * m;

    let mut prev_world = plane.world_position(r, phi);
    let mut prev_dir_world = ray.direction;

    for _ in 0..config.max_steps {
        if r <= horizon {
            break;
        }

        // Termination: escaped (outward and well beyond the scene). Report
        // where and in which direction the ray leaves, so the background can
        // be sampled with the lensed direction.
        if dr_sign > 0.0 && r > escape_radius {
            let (sin_phi, cos_phi) = phi.sin_cos();
            let br = plane.e1 * (r * cos_phi);
            let bt = plane.e2 * (r * sin_phi);
            let dr = dr_sign * radial_function(r, b, m).max(0.0).sqrt();
            let dphi = plane.dphi_sign * b / (r * r);
            let tangent = br * (dr / r.max(1e-9)) + bt * (dphi / r.max(1e-9));
            let dir = if tangent.length_squared() > 1e-12 {
                tangent.normalized()
            } else {
                prev_dir_world
            };
            return GeodesicResult::Escaped {
                steps: total_steps,
                final_radius: r,
                total_length,
                impact_parameter: b,
                final_position: br + bt,
                final_direction: dir,
            };
        }

        if total_length > MAX_PATH_LENGTH {
            break;
        }

        // Turning point: at or beyond the potential barrier the photon must
        // head outward. Checking before the RK4 stage avoids the deadlock
        // where g is marginally negative and dr/dλ clamps to zero.
        if dr_sign < 0.0 && radial_function(r, b, m) <= 1e-9 {
            dr_sign = 1.0;
        }

        let dlambda = if config.adaptive {
            adaptive_orbital_step(r, m, b, dr_sign, config)
        } else {
            config.max_step
        };

        // RK4 on (r, φ):
        //   dr/dλ = dr_sign * sqrt(g(r))   (floored)
        //   dφ/dλ = dphi_sign * b / r²
        let k1_r = deriv_r(r, dr_sign, b, m);
        let k1_phi = deriv_phi(r, plane.dphi_sign, b);

        let r2 = r + k1_r * (dlambda * 0.5);
        let k2_r = deriv_r(r2, dr_sign, b, m);
        let k2_phi = deriv_phi(r2, plane.dphi_sign, b);

        let r3 = r + k2_r * (dlambda * 0.5);
        let k3_r = deriv_r(r3, dr_sign, b, m);
        let k3_phi = deriv_phi(r3, plane.dphi_sign, b);

        let r4 = r + k3_r * dlambda;
        let k4_r = deriv_r(r4, dr_sign, b, m);
        let k4_phi = deriv_phi(r4, plane.dphi_sign, b);

        let r_new = r + (k1_r + 2.0 * k2_r + 2.0 * k3_r + k4_r) * (dlambda / 6.0);
        let phi_new = phi + (k1_phi + 2.0 * k2_phi + 2.0 * k3_phi + k4_phi) * (dlambda / 6.0);

        if !r_new.is_finite() || !phi_new.is_finite() {
            break;
        }

        // Captured: the RK4 step took the photon through the horizon.
        //
        // This must be tested on r_new *before* the clamp below. The clamp
        // exists to keep r away from zero (and out of the singularity in the
        // 1/r terms), but it also stops r from ever getting below the horizon,
        // so an incoming ray instead parks at r = 2M + epsilon, takes
        // progressively tinier steps there until the step budget runs out, and
        // reports MaxStepsReached. Every photon inside the critical impact
        // parameter was being lost that way, which is why the register showed
        // zero captured rays and the rendered "shadow" was only the dark
        // region behind the disk's inner edge.
        if r_new <= horizon {
            total_steps += 1;
            return GeodesicResult::Captured {
                steps: total_steps,
                final_radius: r_new,
                total_length: total_length + dlambda,
                impact_parameter: b,
            };
        }

        // Safety: if the RK4 stage overshot deep into the forbidden region
        // (below the turning point while incoming), flip anyway.
        if dr_sign < 0.0 && radial_function(r_new, b, m) < -1e-6 {
            dr_sign = 1.0;
        }

        // Keep r strictly outside the horizon so the 1/r and 1/r^2 terms stay
        // finite during the step that follows. Capture is already detected
        // above, so this clamp never masks it.
        let r_clamped = r_new.max(horizon + 1e-6);

        // World position and direction. One sin/cos pair supplies both the
        // radial and the tangential basis instead of calling sin_cos twice.
        let (sin_phi, cos_phi) = phi_new.sin_cos();
        let br = plane.e1 * (r_clamped * cos_phi);
        let bt = plane.e2 * (r_clamped * sin_phi);
        let world_pos = br + bt;

        let dr_new = dr_sign * radial_function(r_clamped, b, m).max(0.0).sqrt();
        let dphi_new = plane.dphi_sign * b / (r_clamped * r_clamped);
        let tangent = br * (dr_new / r_clamped.max(1e-9)) + bt * (dphi_new / r_clamped.max(1e-9));
        let ray_dir_world = if tangent.length_squared() > 1e-12 {
            tangent.normalized()
        } else {
            prev_dir_world
        };

        total_steps += 1;
        total_length += dlambda;

        // --- Disk-plane (y = 0) crossing detection ---
        if prev_world.y * world_pos.y < 0.0 {
            let t = (prev_world.y / (prev_world.y - world_pos.y)).clamp(0.0, 1.0);
            let phi_cross = phi + (phi_new - phi) * t;
            let r_cross = r + (r_clamped - r) * t;
            let cross_pos = plane.world_position(r_cross, phi_cross);

            if params.is_in_disk(r_cross) && cross_pos.is_finite() {
                // The photon's physical propagation direction (emitter to
                // observer) is the reverse of the backward-traced ray.
                let cross_dir = -(prev_dir_world + (ray_dir_world - prev_dir_world) * t);
                let _ = crossings.push(crate::physics::DiskCrossing {
                    radius: r_cross,
                    position: cross_pos,
                    direction: cross_dir.normalized(),
                    impact_parameter: b,
                    crossing_index: crossings.len() as u32,
                });
            }
        }

        // Regular step callback, with the state at the start of this step.
        if !step_callback(&GeodesicStep {
            position: prev_world,
            direction: prev_dir_world,
            step_size: dlambda,
            radius: r,
            energy: 1.0,
            angular_momentum: b,
            impact_parameter: b,
        }) {
            return GeodesicResult::CallbackStop {
                steps: total_steps,
                final_radius: r,
                total_length,
            };
        }

        prev_world = world_pos;
        prev_dir_world = ray_dir_world;
        r = r_clamped;
        phi = phi_new;
    }

    if r <= horizon {
        return GeodesicResult::Captured {
            steps: total_steps,
            final_radius: r,
            total_length,
            impact_parameter: b,
        };
    }

    GeodesicResult::MaxStepsReached {
        steps: total_steps,
        final_radius: r,
        total_length,
    }
}

#[inline]
fn deriv_r(r: f32, dr_sign: f32, b: f32, m: f32) -> f32 {
    dr_sign * radial_function(r, b, m).max(G_FLOOR).sqrt()
}

#[inline]
fn deriv_phi(r: f32, dphi_sign: f32, b: f32) -> f32 {
    dphi_sign * b / (r * r)
}

/// Adaptive step size in the affine parameter λ.
///
/// The step is bounded by *progress*, not by distance from the photon sphere:
///   - Δφ ≤ max_dphi   (angular progress; photons move fast near r = 3M)
///   - Δr ≤ max_dr     (radial progress, so the horizon is never skipped)
///   - never smaller than min_step, never larger than max_step
///
/// This keeps the per-step cost roughly constant along the whole trajectory
/// and lets near-photon rays whirl many times without exhausting the budget.
fn adaptive_orbital_step(r: f32, m: f32, b: f32, dr_sign: f32, config: &GeodesicConfig) -> f32 {
    let horizon = 2.0 * m;
    let g = radial_function(r, b, m).max(0.0);

    let dphi_speed = (b / (r * r)).max(1e-4);
    let step_from_phi = config.max_dphi / dphi_speed;

    // Radial speed. This already tends to zero at the turning point, so the
    // step self-limits there; an extra cap would make the ray crawl.
    let dr_speed = g.sqrt();
    let step_from_radial = if dr_speed > 1e-4 {
        config.max_dr / dr_speed
    } else {
        f32::INFINITY
    };

    // Very close to the horizon, slow right down so the capture point is
    // always resolved (cheap: only a handful of steps).
    let dist_horizon = (r - horizon) / m;
    let step_from_horizon = if dist_horizon < 0.5 {
        config.max_step * (dist_horizon.max(0.02) / 0.5)
    } else {
        f32::INFINITY
    };

    let mut dlambda = step_from_phi
        .min(step_from_radial)
        .min(step_from_horizon)
        .min(config.max_step);

    if dr_sign < 0.0 && g < 0.02 {
        dlambda = dlambda.min(config.min_step * 2.0);
    }

    dlambda.max(config.min_step)
}
