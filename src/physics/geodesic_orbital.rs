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
    /// Impact parameter b = L/E (with E = 1, so L = b).
    pub b: f32,
    /// Initial radius.
    pub r0: f32,
    /// Sign of the radial velocity at the start (+1 = outgoing, -1 = incoming).
    pub dr_sign: f32,
    /// Sign of the angular velocity at the start.
    pub dphi_sign: f32,
}

impl OrbitalPlane {
    /// Build the orbital plane for a camera ray.
    ///
    /// For an observer at radius r0 aiming with unit direction `dir`, the
    /// impact parameter is b = |r0 × dir| = r0 · sin(angle between dir and
    /// the radial direction).
    pub fn from_ray(ray: Ray, metric: &SchwarzschildMetric) -> Self {
        let r0 = ray.origin.length().max(metric.horizon_radius() + 1e-6);
        let e1 = ray.origin * (1.0 / r0);
        let d = ray.direction;

        let dr0 = d.dot(e1);
        // Tangential component of the direction, in the plane spanned by e1 and e2
        let tang_vec = d - e1 * dr0;
        let tang_len = tang_vec.length();

        // b = r0 * |tangential direction| (unit dir, so this is r0*sin(angle))
        let b = r0 * tang_len;

        let e2 = if tang_len > 1e-9 {
            tang_vec * (1.0 / tang_len)
        } else {
            // Purely radial ray: pick any perpendicular
            if e1.x.abs() < 0.9 {
                e1.cross(Vec3::X)
            } else {
                e1.cross(Vec3::Y)
            }
            .normalized()
        };

        let normal = e1.cross(e2).normalized();

        Self {
            e1,
            e2,
            normal,
            b,
            r0,
            dr_sign: if dr0 >= 0.0 { 1.0 } else { -1.0 },
            dphi_sign: if d.dot(e2) >= 0.0 { 1.0 } else { -1.0 },
        }
    }

    /// World-space position from polar coordinates (r, φ) in the plane.
    pub fn world_position(&self, r: f32, phi: f32) -> Vec3 {
        let (s, c) = phi.sin_cos();
        self.e1 * (r * c) + self.e2 * (r * s)
    }

    /// World-space radial unit vector at polar angle φ.
    pub fn world_radial(&self, phi: f32) -> Vec3 {
        let (s, c) = phi.sin_cos();
        self.e1 * c + self.e2 * s
    }

    /// World-space tangential unit vector at polar angle φ.
    pub fn world_tangential(&self, phi: f32) -> Vec3 {
        let (s, c) = phi.sin_cos();
        self.e1 * (-s) + self.e2 * c
    }
}

/// Radial function for null geodesics: g(r) = 1 - V_eff(r) with E = 1.
///
/// (dr/dλ)² = g(r), where V_eff(r) = b²(1 - 2M/r) / r².
///
/// g(r) < 0 in the forbidden region (between the horizon and the photon
/// sphere when b < b_crit). For b > b_crit the turning point is where g = 0.
#[inline]
fn radial_function(r: f32, b: f32, m: f32) -> f32 {
    let f = 1.0 - 2.0 * m / r;
    1.0 - b * b * f / (r * r)
}

/// Floor applied to g(r) when computing dr/dλ.
///
/// Without it, dr/dλ = √g → 0 at the turning point and r never actually
/// reaches r_t (it approaches asymptotically), so the sign never flips and
/// the ray crawls forever. The floor guarantees inward progress; the
/// overshoot past r_t is then caught by the `g < 0` check that flips the
/// sign. The error introduced is bounded by one step and only matters
/// within that single step of the turning point, where the motion is
/// dominated by dφ/dλ anyway.
const G_FLOOR: f32 = 0.04;

/// Integrate a null geodesic in Schwarzschild using the exact orbital-plane
/// formulation with RK4 in the affine parameter λ.
///
/// Conserves E and L exactly (E = 1, L = b), giving physically accurate ray
/// bending, the photon sphere at r = 3M, and the critical impact parameter
/// b_crit = 3√3 M for photon capture. Multiple disk-plane crossings emerge
/// naturally from the geometry, producing gravitational lensing.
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

    // Affine-parameter step size
    let step = if config.adaptive {
        0.0 // computed below
    } else {
        config.max_step
    };
    let _ = step;

    // State: (r, φ, dr/dλ, dφ/dλ) with signs handled via dr_sign / dphi_sign
    let mut r = plane.r0.max(horizon + 1e-6);
    let mut phi = 0.0f32;

    // Evaluate radial function at the start to get initial dr/dλ
    let g0 = radial_function(r, b, m).max(0.0);
    let dr_dlambda = plane.dr_sign * g0.sqrt();
    let dphi_dlambda = plane.dphi_sign * b / (r * r);

    let mut total_steps = 0u32;
    let mut total_length = 0.0f32;
    let mut dr_sign = plane.dr_sign;

    // World position of the previous step for plane-crossing detection
    let mut prev_world = plane.world_position(r, phi);
    let mut prev_dir_world = ray.direction;

    // Hard limits to prevent runaway integration near critical orbits
    const MAX_PATH_LENGTH: f32 = 400.0;
    // Once a ray is heading outward and past the scene, it is gone. Using the
    // larger of the camera radius and the disk outer radius avoids cutting off
    // rays that are still inside the scene on their way out.
    let escape_radius = params.disk_outer_radius.max(plane.r0) + 12.0 * m;
    let _ = (dr_dlambda, dphi_dlambda);

    for _ in 0..config.max_steps {
        // Termination: captured by the horizon
        if r <= horizon {
            return GeodesicResult::Captured {
                steps: total_steps,
                final_radius: r,
                total_length,
                impact_parameter: b,
            };
        }

        // Termination: escaped (outward and well beyond the scene)
        if dr_sign > 0.0 && r > escape_radius {
            // Report where and in which direction the ray leaves, so the
            // background can be sampled with the lensed direction.
            let e_r = plane.world_radial(phi);
            let e_phi = plane.world_tangential(phi);
            let dr = dr_sign * radial_function(r, b, m).max(0.0).sqrt();
            let dphi = plane.dphi_sign * b / (r * r);
            let tangent = e_r * dr + e_phi * (r * dphi);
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
                final_position: plane.world_position(r, phi),
                final_direction: dir,
            };
        }

        if total_length > MAX_PATH_LENGTH {
            return GeodesicResult::MaxStepsReached {
                steps: total_steps,
                final_radius: r,
                total_length,
            };
        }

        // Adaptive step in λ: smallest near the photon sphere, where the
        // trajectory is most rapidly curved and the photon ring forms.
        let dlambda = if config.adaptive {
            adaptive_orbital_step(r, m, b, dr_sign, config)
        } else {
            config.max_step
        };

        // Turning point: at or beyond the potential barrier the photon must head
        // outward. Checking BEFORE the RK4 stage avoids the deadlock where g
        // is marginally negative and dr/dλ clamps to 0 (so r never moves).
        if dr_sign < 0.0 && radial_function(r, b, m) <= 1e-9 {
            dr_sign = 1.0;
        }

        // RK4 on (r, φ). ∂/∂λ:
        //   dr/dλ   = dr_sign * sqrt(g(r))
        //   dφ/dλ   = dphi_sign * b / r²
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

        // Guard: non-finite
        if !r_new.is_finite() || !phi_new.is_finite() {
            return GeodesicResult::MaxStepsReached {
                steps: total_steps,
                final_radius: r,
                total_length,
            };
        }

        // Captured: the RK4 step took us through the horizon
        if r_new <= horizon {
            return GeodesicResult::Captured {
                steps: total_steps,
                final_radius: r_new,
                total_length,
                impact_parameter: b,
            };
        }

        // Safety: if the RK4 stage overshot deep into the forbidden region
        // (r_new below the turning point while incoming), flip anyway.
        if dr_sign < 0.0 && radial_function(r_new, b, m) < -1e-6 {
            dr_sign = 1.0;
        }

        let r_clamped = r_new.max(horizon + 1e-6);

        // World-space position and direction at the new point. One sin/cos
        // pair supplies both the radial and the tangential basis, instead of
        // calling sin_cos twice (as world_position/world_radial would).
        let (sin_phi, cos_phi) = phi_new.sin_cos();
        let br = plane.e1 * (r_clamped * cos_phi);
        let bt = plane.e2 * (r_clamped * sin_phi);
        let world_pos = br + bt;

        let dr_new = dr_sign * radial_function(r_clamped, b, m).max(0.0).sqrt();
        let dphi_new = plane.dphi_sign * b / (r_clamped * r_clamped);
        // Tangent in world space (unnormalized): dr/dλ ê_r + r dφ/dλ ê_φ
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
            // Interpolate in polar coordinates for accuracy
            let phi_cross = phi + (phi_new - phi) * t;
            let r_cross = r + (r_clamped - r) * t;
            let cross_pos = plane.world_position(r_cross, phi_cross);

            if params.is_in_disk(r_cross) && cross_pos.is_finite() {
                // Direction of the backward ray; the photon's physical
                // propagation direction (emitter → observer) is the reverse.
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

        // Regular step callback (state at the start of this step).
        let step_info = GeodesicStep {
            position: prev_world,
            direction: prev_dir_world,
            step_size: dlambda,
            radius: r,
            energy: 1.0,
            angular_momentum: b,
            impact_parameter: b,
        };
        if !step_callback(&step_info) {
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
/// Adaptive step size in the affine parameter λ.
///
/// The step is bounded by *progress*, not by distance from the photon sphere:
///   - Δφ ≤ MAX_DPHI   (angular progress; photons move fast near r=3M)
///   - Δr ≤ MAX_DR     (radial progress, so the horizon is never skipped)
///   - never smaller than min_step, never larger than max_step
///
/// This keeps the per-step cost roughly constant along the whole trajectory
/// and lets near-photon rays whirl many times without exhausting the budget.
fn adaptive_orbital_step(r: f32, m: f32, b: f32, _dr_sign: f32, config: &GeodesicConfig) -> f32 {
    let horizon = 2.0 * m;
    let g = radial_function(r, b, m).max(0.0);

    // Angular speed: |dφ/dλ| = b / r²
    let dphi_speed = (b / (r * r)).max(1e-4);
    let step_from_phi = config.max_dphi / dphi_speed;

    // Radial speed: |dr/dλ| = sqrt(g). Note this already → 0 at the turning
    // point, so the step self-limits there; no extra cap is needed (and an
    // extra cap makes the ray crawl and exhaust its budget).
    let dr_speed = g.sqrt();
    let step_from_radial = if dr_speed > 1e-4 {
        config.max_dr / dr_speed
    } else {
        f32::INFINITY
    };

    // Very close to the horizon, slow right down so we always resolve the
    // capture point (cheap: only a handful of steps).
    let dist_horizon = (r - horizon) / m;
    let step_from_horizon = if dist_horizon < 0.5 {
        config.max_step * (dist_horizon.max(0.02) / 0.5)
    } else {
        f32::INFINITY
    };

    let dlambda = step_from_phi
        .min(step_from_radial)
        .min(step_from_horizon)
        .min(config.max_step);

    dlambda.max(config.min_step)
}

/// Analytic test: does a ray with impact parameter b get captured?
pub fn is_captured_by_impact_parameter(b: f32, metric: &SchwarzschildMetric) -> bool {
    b < 3.0 * 3.0_f32.sqrt() * metric.mass
}
