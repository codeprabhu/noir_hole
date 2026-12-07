use crate::math::Vec3;

/// Schwarzschild metric constants and helpers.
/// All quantities in geometric units (G = c = 1).
/// Mass M = 1 corresponds to horizon at r = 2, photon sphere at r = 3, ISCO at r = 6.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SchwarzschildMetric {
    pub mass: f32,
}

impl SchwarzschildMetric {
    pub fn new(mass: f32) -> Self {
        assert!(
            mass > 0.0 && mass.is_finite(),
            "Mass must be positive and finite"
        );
        Self { mass }
    }

    /// Event horizon radius: r_s = 2M
    pub fn horizon_radius(&self) -> f32 {
        2.0 * self.mass
    }

    /// Photon sphere radius: r_ph = 3M
    pub fn photon_sphere_radius(&self) -> f32 {
        3.0 * self.mass
    }

    /// Innermost stable circular orbit: r_isco = 6M
    pub fn isco_radius(&self) -> f32 {
        6.0 * self.mass
    }

    /// Gravitational time dilation factor: sqrt(1 - 2M/r)
    /// Returns 0 at horizon, 1 at infinity
    pub fn time_dilation(&self, r: f32) -> f32 {
        let r = r.max(self.horizon_radius() + 1e-6);
        (1.0 - 2.0 * self.mass / r).max(0.0).sqrt()
    }

    /// Gravitational redshift factor for photon emitted at r_emit, observed at infinity
    /// E_obs / E_emit = sqrt(1 - 2M/r_emit)
    pub fn gravitational_redshift(&self, r_emit: f32) -> f32 {
        self.time_dilation(r_emit)
    }

    /// Effective potential for null geodesics: V(r) = L^2/(2r^2) * (1 - 2M/r)
    /// where L is angular momentum (impact parameter b = L/E)
    pub fn effective_potential_null(&self, r: f32, impact_parameter: f32) -> f32 {
        let r = r.max(self.horizon_radius() + 1e-6);
        let term = 1.0 - 2.0 * self.mass / r;
        impact_parameter * impact_parameter * term / (2.0 * r * r)
    }

    /// Deflection angle for large impact parameter (weak field): δ ≈ 4M/b
    pub fn deflection_angle_weak(&self, impact_parameter: f32) -> f32 {
        4.0 * self.mass / impact_parameter
    }

    /// Critical impact parameter for photon capture: b_crit = 3√3 M ≈ 5.196 M
    pub fn critical_impact_parameter(&self) -> f32 {
        3.0 * 3.0_f32.sqrt() * self.mass
    }
}

impl Default for SchwarzschildMetric {
    fn default() -> Self {
        Self::new(1.0)
    }
}

/// Scene-scale physics parameters derived from config.
#[derive(Clone, Copy, Debug)]
pub struct PhysicsParams {
    pub metric: SchwarzschildMetric,
    pub disk_inner_radius: f32,
    pub disk_outer_radius: f32,
    pub disk_rotation_velocity: f32, // v/c at ISCO
}

impl PhysicsParams {
    pub fn new(
        mass: f32,
        disk_inner_radius: f32,
        disk_outer_radius: f32,
        disk_rotation_velocity: f32,
    ) -> Self {
        Self {
            metric: SchwarzschildMetric::new(mass),
            disk_inner_radius,
            disk_outer_radius,
            disk_rotation_velocity,
        }
    }

    pub fn is_in_disk(&self, r: f32) -> bool {
        r >= self.disk_inner_radius && r <= self.disk_outer_radius
    }

    pub fn is_inside_horizon(&self, r: f32) -> bool {
        r <= self.metric.horizon_radius()
    }

    pub fn is_escaped(&self, r: f32, pos: Vec3, dir: Vec3) -> bool {
        // Far from BH and moving outward
        r > 20.0 * self.metric.mass && pos.dot(dir) > 0.0
    }
}
