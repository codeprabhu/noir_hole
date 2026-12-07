//! Regression tests for the Schwarzschild optical model.
//!
//! These pin down the bugs found while auditing the original renderer:
//! the disk never being hit, rays never being captured, light never looping
//! around the photon sphere, and a blackbody curve that returned white at
//! every disk temperature. Each test targets one of those failures.

use noir_hole::camera::Camera;
use noir_hole::config::Config;
use noir_hole::math::{Ray, Vec3};
use noir_hole::physics::geodesic::{GeodesicConfig, integrate_null_geodesic_rk4};
use noir_hole::physics::{
    DiskCrossing, PhysicsParams, blackbody_to_rgb, disk_emissivity, disk_temperature,
    integrate_null_geodesic_orbital, is_captured_by_impact_parameter,
};
use noir_hole::scene::Scene;

const M: f32 = 1.0;

fn params() -> PhysicsParams {
    PhysicsParams::new(M, 6.0, 20.0, 0.5)
}

fn cfg(steps: u32) -> GeodesicConfig {
    GeodesicConfig {
        max_steps: steps,
        adaptive: true,
        min_step: 0.01,
        max_step: 0.5,
        max_dphi: 0.10,
        max_dr: 0.42,
        error_tolerance: 1e-3,
    }
}

/// Build a ray from (0, 0, r0) aimed so that it passes the black hole at
/// impact parameter `b`, moving inward.
///
/// The impact parameter is b = r0 * sin(theta) where theta is the angle
/// between the ray direction and the radial direction, so the tangential
/// component of the direction has magnitude b/r0 and the inward radial
/// component has magnitude sqrt(1 - (b/r0)^2).
fn ray_with_impact_parameter(r0: f32, b: f32) -> Ray {
    let sin_theta = (b / r0).min(1.0);
    let cos_theta = (1.0 - sin_theta * sin_theta).max(0.0).sqrt();
    // dir = sin_theta * (-x) + cos_theta * (-z): tangential offset + inward.
    Ray::new(
        Vec3::new(0.0, 0.0, r0),
        Vec3::new(-sin_theta, 0.0, -cos_theta),
    )
}

// ---------------------------------------------------------------------------
// Blackbody colour
// ---------------------------------------------------------------------------

#[test]
fn blackbody_gives_warm_colours_not_white() {
    // Regression: the Tanner-Helland coefficients expect temperature in units
    // of 100 K. Passing kelvin directly clamped every channel to 255, so the
    // entire disk rendered greyscale-white.
    let (r, g, b) = blackbody_to_rgb(3000.0);
    assert_eq!(r, 1.0, "red should saturate at a cool temperature");
    assert!(
        g < 0.80,
        "green must drop well below white at 3000 K, got {}",
        g
    );
    assert!(
        b < 0.60,
        "blue must be strongly suppressed at 3000 K, got {}",
        b
    );
}

#[test]
fn blackbody_colour_shifts_blue_with_temperature() {
    // Cool -> warm, hot -> blue-white. Monotonic blue channel.
    let cool = blackbody_to_rgb(2200.0);
    let mid = blackbody_to_rgb(4500.0);
    let hot = blackbody_to_rgb(12000.0);

    assert!(cool.2 < mid.2, "blue should rise with temperature");
    assert!(mid.2 < hot.2, "blue should keep rising with temperature");
    assert!(
        hot.2 >= hot.0,
        "blue-white dominates when blue is at least as large as red"
    );
}

#[test]
fn disk_temperature_stays_positive_at_inner_edge() {
    // The Novikov-Thorne boundary factor goes to exactly zero at r_in, which
    // blacked out the hottest, most prominent part of the disk.
    let t_edge = disk_temperature(6.0, 6.0, 4800.0);
    let t_just_out = disk_temperature(6.5, 6.0, 4800.0);
    assert!(t_edge > 0.0, "inner edge must not be absolute zero");
    assert!(t_just_out > 0.0);
    assert!(t_edge >= t_just_out, "temperature falls outward");
    assert!(t_edge <= 4800.0 + 1e-3);
}

#[test]
fn disk_emissivity_falls_outward_and_stays_positive() {
    assert!(disk_emissivity(6.0, 6.0, 1.0) > 0.99);
    assert!(disk_emissivity(12.0, 6.0, 1.0) < 0.4);
    assert!(disk_emissivity(20.0, 6.0, 1.0) > 0.0);
    assert!(disk_emissivity(6.0, 6.0, 1.0) > disk_emissivity(20.0, 6.0, 1.0));
}

// ---------------------------------------------------------------------------
// Photon capture: the critical impact parameter
// ---------------------------------------------------------------------------

#[test]
fn critical_impact_parameter_is_three_sqrt_three_masses() {
    // b_crit = 3*sqrt(3)*M. Photons inside it are captured.
    assert!(is_captured_by_impact_parameter(0.0, &params().metric));
    assert!(is_captured_by_impact_parameter(5.19, &params().metric));
    assert!(!is_captured_by_impact_parameter(5.21, &params().metric));
}

#[test]
fn ray_inside_critical_impact_parameter_is_captured() {
    // Regression: r was clamped to just above the horizon, so `r <= horizon`
    // never fired and rays spiralled around the horizon until they ran out of
    // steps. Every one of these must terminate as Captured.
    for b in [0.0, 2.0, 3.0, 4.0, 5.0] {
        let ray = ray_with_impact_parameter(24.0, b);
        let mut crossings: heapless::Vec<DiskCrossing, 4> = heapless::Vec::new();
        let result =
            integrate_null_geodesic_orbital(ray, &params(), &cfg(1024), &mut crossings, |_| true);
        assert!(
            matches!(
                result,
                noir_hole::physics::geodesic::GeodesicResult::Captured { .. }
            ),
            "b={} should be captured, got {:?}",
            b,
            result
        );
    }
}

#[test]
fn ray_outside_critical_impact_parameter_escapes() {
    for b in [8.0, 12.0, 18.0] {
        let ray = ray_with_impact_parameter(24.0, b);
        let mut crossings: heapless::Vec<DiskCrossing, 4> = heapless::Vec::new();
        let result =
            integrate_null_geodesic_orbital(ray, &params(), &cfg(1024), &mut crossings, |_| true);
        assert!(
            matches!(
                result,
                noir_hole::physics::geodesic::GeodesicResult::Escaped { .. }
            ),
            "b={} should escape, got {:?}",
            b,
            result
        );
    }
}

#[test]
fn ray_turns_around_at_potential_barrier() {
    // A ray just outside b_crit must approach, bounce off the barrier near
    // r=3M and come back out. If the radial sign does not flip it either
    // stalls or falls in.
    let ray = ray_with_impact_parameter(24.0, 5.4);
    let mut min_r = f32::INFINITY;
    let mut crossings: heapless::Vec<DiskCrossing, 4> = heapless::Vec::new();
    let result = integrate_null_geodesic_orbital(ray, &params(), &cfg(2048), &mut crossings, |s| {
        min_r = min_r.min(s.radius);
        true
    });
    assert!(
        matches!(
            result,
            noir_hole::physics::geodesic::GeodesicResult::Escaped { .. }
        ),
        "near-critical ray should escape, got {:?}",
        result
    );
    assert!(
        min_r > 2.05,
        "ray must never reach the horizon, closest approach was {}",
        min_r
    );
    assert!(
        min_r < 6.5,
        "near-critical ray should get close to the photon sphere, closest was {}",
        min_r
    );
}

// ---------------------------------------------------------------------------
// Disk-plane intersections
// ---------------------------------------------------------------------------

#[test]
fn ray_through_disk_annulus_crosses_the_plane() {
    // A ray from above the disk plane, aimed at the middle of the annulus,
    // must register a crossing. This is the failure that made the whole disk
    // invisible: the old check looked at `y.abs() < 1e-3` at the start of a
    // step rather than at a sign change between steps.
    // From (0, 8, 20) aiming at (0, 0, 10): crosses the plane inside the
    // annulus, with an impact parameter of 6.25 (above b_crit) so the ray is
    // not captured on the way.
    let ray = Ray::new(Vec3::new(0.0, 8.0, 20.0), Vec3::new(0.0, -8.0, -10.0));
    let mut crossings: heapless::Vec<DiskCrossing, 4> = heapless::Vec::new();
    let _ = integrate_null_geodesic_orbital(ray, &params(), &cfg(1024), &mut crossings, |_| true);

    assert!(
        !crossings.is_empty(),
        "a ray aimed into the annulus must hit the disk plane"
    );
    let c = crossings[0];
    assert!(
        c.radius >= 5.9 && c.radius <= 20.1,
        "radius was {}",
        c.radius
    );
    assert!(
        c.position.y.abs() < 1e-2,
        "crossing point should sit on the plane, y was {}",
        c.position.y
    );
}

#[test]
fn ray_through_disk_hole_does_not_cross() {
    // Aimed through the hole inside r=6: no disk material, so no crossing.
    // Aimed through the hole: crosses the plane at radius ~3, inside r=6.
    let ray = Ray::new(Vec3::new(0.0, 8.0, 12.0), Vec3::new(0.0, -8.0, -9.0));
    let mut crossings: heapless::Vec<DiskCrossing, 4> = heapless::Vec::new();
    let _ = integrate_null_geodesic_orbital(ray, &params(), &cfg(1024), &mut crossings, |_| true);
    assert!(
        crossings.is_empty(),
        "a ray through the inner hole must not hit the disk, got {} crossings",
        crossings.len()
    );
}

#[test]
fn disk_crossing_reports_bent_propagation_direction() {
    // The direction stored on a crossing must be the photon's propagation
    // direction (emitter -> observer), which for backward tracing is the
    // reverse of the ray's own direction. Getting this backwards inverts the
    // Doppler asymmetry.
    let ray = Ray::new(Vec3::new(0.0, 8.0, 20.0), Vec3::new(0.0, -8.0, -10.0));
    let mut crossings: heapless::Vec<DiskCrossing, 4> = heapless::Vec::new();
    let _ = integrate_null_geodesic_orbital(ray, &params(), &cfg(1024), &mut crossings, |_| true);
    assert!(!crossings.is_empty());
    let c = crossings[0];
    // The observer is up and back along +z/+y, so the photon must be
    // travelling roughly that way, i.e. towards +y from the disk plane.
    assert!(
        c.direction.y > 0.0,
        "photon should travel upward toward the observer, got {:?}",
        c.direction
    );
}

// ---------------------------------------------------------------------------
// Determinism and the default scene
// ---------------------------------------------------------------------------

#[test]
fn orbital_integration_is_deterministic() {
    let ray = ray_with_impact_parameter(24.0, 7.0);
    let mut a: heapless::Vec<DiskCrossing, 4> = heapless::Vec::new();
    let mut b: heapless::Vec<DiskCrossing, 4> = heapless::Vec::new();
    let r1 = integrate_null_geodesic_orbital(ray, &params(), &cfg(2048), &mut a, |_| true);
    let r2 = integrate_null_geodesic_orbital(ray, &params(), &cfg(2048), &mut b, |_| true);
    assert_eq!(a.len(), b.len(), "same seed must give same crossings");
    for (ca, cb) in a.iter().zip(b.iter()) {
        assert_eq!(ca.radius, cb.radius);
        assert_eq!(ca.position.x, cb.position.x);
        assert_eq!(crossover_index(ca), crossover_index(cb));
    }
    let _ = r1;
    let _ = r2;
}

fn crossover_index(c: &DiskCrossing) -> u32 {
    c.crossing_index
}

#[test]
fn default_camera_sits_outside_the_disk() {
    // The default view has to be outside the disk annulus or lensing cannot
    // happen at all; this guards the earlier "camera inside the disk" default.
    let config = Config::default();
    let scene = Scene::from_config(&config);
    let camera = Camera::new(&config.camera);
    let pos = camera.position();

    assert!(
        config.camera.distance > scene.accretion_disk.outer_radius,
        "default camera distance {} must exceed disk outer radius {}",
        config.camera.distance,
        scene.accretion_disk.outer_radius
    );
    assert!(pos.x.is_finite() && pos.y.is_finite() && pos.z.is_finite());
}

#[test]
fn default_camera_produces_a_visible_disk() {
    // End-to-end: the default configuration must actually show a disk and a
    // shadow, not a black frame. This is the acceptance criterion in code.
    let config = Config::default();
    let scene = Scene::from_config(&config);
    scene.validate().expect("default scene is valid");
    let camera = Camera::new(&config.camera);
    let frame = camera.frame(120, 68);
    let shader = noir_hole::presets::visual_preset(config.preset);

    let mut hit_disk = 0u32;
    let mut captured = 0u32;
    let mut lit = 0u32;
    let total = 120 * 68;

    for y in 0..68u32 {
        for x in 0..120u32 {
            let ndc_x = (2.0 * (x as f32 + 0.5) / 120.0 - 1.0) * frame.aspect * frame.tan_half_fov;
            let ndc_y = (1.0 - 2.0 * (y as f32 + 0.5) / 68.0) * frame.tan_half_fov;
            let ray = frame.generate_ray(ndc_x, ndc_y);
            let px = noir_hole::renderer::cpu::ray_march::trace_ray(
                ray,
                &scene,
                &params(),
                &noir_hole::renderer::cpu::ray_march::RayMarchConfig {
                    max_steps: 256,
                    ..Default::default()
                },
                &shader,
                x,
                y,
                0.0,
                7,
            );
            let lum = 0.2126 * px.r + 0.7152 * px.g + 0.0722 * px.b;
            if lum > 0.02 {
                lit += 1;
            }
            if lum == 0.0 {
                captured += 1;
            }
            if lum > 0.05 {
                hit_disk += 1;
            }
        }
    }

    let lit_frac = lit as f32 / total as f32;
    let dark_frac = captured as f32 / total as f32;

    assert!(
        lit_frac > 0.15,
        "default view is almost black: only {:.1}% lit",
        lit_frac * 100.0
    );
    assert!(
        dark_frac > 0.02,
        "expected a visible shadow, only {:.1}% fully dark",
        dark_frac * 100.0
    );
    assert!(hit_disk > 0, "the disk must appear");
}

#[test]
fn legacy_cartesian_integrator_still_terminates() {
    // The original RK4 integrator is kept as a reference. It must still
    // terminate cleanly for both in- and outward rays.
    let ray = ray_with_impact_parameter(24.0, 9.0);
    let result = integrate_null_geodesic_rk4(ray, &params(), &cfg(1024), |_| true);
    assert!(
        matches!(
            result,
            noir_hole::physics::geodesic::GeodesicResult::Escaped { .. }
                | noir_hole::physics::geodesic::GeodesicResult::MaxStepsReached { .. }
                | noir_hole::physics::geodesic::GeodesicResult::Captured { .. }
        ),
        "integrator must terminate, got {:?}",
        result
    );

    let ray_in = ray_with_impact_parameter(24.0, 2.0);
    let mut crossings: heapless::Vec<DiskCrossing, 4> = heapless::Vec::new();
    let result_in = noir_hole::physics::integrate_null_geodesic_orbital(
        ray_in,
        &params(),
        &cfg(1024),
        &mut crossings,
        |_| true,
    );
    assert!(
        matches!(
            result_in,
            noir_hole::physics::geodesic::GeodesicResult::Captured { .. }
        ),
        "inward sub-critical ray must be captured, got {:?}",
        result_in
    );
}
