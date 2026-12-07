use crate::camera::Camera;
use crate::config::{Config, RenderConfig};
use crate::error::RenderError;
use crate::math::Vec3;
use crate::physics::PhysicsParams;
use crate::renderer::backend::{FrameBuffer, Pixel, RenderBackend};
use crate::renderer::cpu::disk_shader::{DiskShaderParams, EmissivityProfile, TemperatureProfile};
use crate::renderer::cpu::{
    CpuRenderer, ray_march::RayMarchConfig, ray_march::trace_ray, ray_march::trace_ray_crossings,
};
use crate::rng::RngStreams;
use crate::scene::Scene;
use image::{ImageBuffer, Rgb};
use std::time::Instant;

/// Render a single frame to PNG file.
pub fn render_to_png(config: Config, render_config: RenderConfig) -> Result<(), RenderError> {
    let start_time = Instant::now();

    // Initialize scene
    let scene = Scene::from_config(&config);
    scene.validate()?;

    // Initialize camera
    let camera = Camera::new(&config.camera);

    // Initialize renderer
    let mut renderer = CpuRenderer::new();
    renderer.set_quality(&crate::presets::QualityConfig::from_preset(config.quality));
    renderer.set_visual_preset(&crate::presets::visual_preset(config.preset));
    renderer.set_compositing(crate::renderer::cpu::CompositingConfig {
        tone_mapping: config.rendering.tone_mapping,
        vignette_strength: config.rendering.vignette_strength,
        grain_strength: config.rendering.film_grain_strength,
        exposure: config.rendering.exposure,
    });
    renderer.set_bloom(crate::renderer::cpu::bloom::BloomConfig {
        enabled: config.rendering.bloom_enabled,
        threshold: config.rendering.bloom_threshold,
        strength: config.rendering.bloom_strength,
        ..crate::renderer::cpu::bloom::BloomConfig::default()
    });

    // Set up deterministic RNG
    let master_seed = if config.seed == 0 {
        rand::random()
    } else {
        config.seed
    };
    renderer.set_master_seed(master_seed);

    // Create framebuffer
    let mut framebuffer = FrameBuffer::new(render_config.width, render_config.height);

    // Initialize RNG streams
    let mut rng_streams = RngStreams::new(master_seed);

    // Render frame
    eprintln!(
        "Rendering {}x{}...",
        render_config.width, render_config.height
    );
    let camera_frame = camera.frame(render_config.width, render_config.height);
    let render_start = Instant::now();

    renderer.render_frame(
        &scene,
        &camera_frame,
        0.0,
        &mut rng_streams.master_stream(),
        &mut framebuffer,
    );

    let render_time = render_start.elapsed();
    eprintln!("Render time: {:.2?}", render_time);

    // Compute and print statistics
    print_render_stats(&framebuffer, &config, master_seed);

    // Save debug layers if requested
    if render_config.debug_layers {
        save_debug_layers(
            &config,
            &scene,
            &camera_frame,
            master_seed,
            render_config.width,
            render_config.height,
            &render_config.output,
        )?;
    }

    // Save final image
    save_framebuffer_to_png(&framebuffer, &render_config.output)?;
    eprintln!("Saved to: {}", render_config.output.display());
    eprintln!("Total time: {:.2?}", start_time.elapsed());

    Ok(())
}

/// Print rendering statistics.
fn print_render_stats(framebuffer: &FrameBuffer, config: &Config, seed: u64) {
    let mut min_lum = f32::INFINITY;
    let mut max_lum = 0.0f32;
    let mut sum_lum = 0.0f32;
    let mut negligible_count = 0u32;
    let total_pixels = (framebuffer.width * framebuffer.height) as u64;

    for y in 0..framebuffer.height {
        for x in 0..framebuffer.width {
            let pixel = framebuffer.get(x, y);
            let lum = 0.2126 * pixel.r + 0.7152 * pixel.g + 0.0722 * pixel.b;
            min_lum = min_lum.min(lum);
            max_lum = max_lum.max(lum);
            sum_lum += lum;
            if lum < 0.001 {
                negligible_count += 1;
            }
        }
    }

    let mean_lum = sum_lum / total_pixels as f32;
    let negligible_pct = (negligible_count as f64 / total_pixels as f64) * 100.0;

    eprintln!("\n=== Render Statistics ===");
    eprintln!("Seed: {}", seed);
    eprintln!("Resolution: {}x{}", framebuffer.width, framebuffer.height);
    eprintln!(
        "Camera: dist={:.2}, yaw={:.3}, pitch={:.3}, fov={:.1}°",
        config.camera.distance,
        config.camera.yaw,
        config.camera.pitch,
        config.camera.vertical_fov_deg
    );
    eprintln!("Mass: M={:.2}", config.physics.mass_m);
    eprintln!(
        "Disk: inner={:.2}, outer={:.2}",
        config.physics.disk_inner_radius, config.physics.disk_outer_radius
    );
    eprintln!("Min luminance: {:.6}", min_lum);
    eprintln!("Max luminance: {:.6}", max_lum);
    eprintln!("Mean luminance: {:.6}", mean_lum);
    eprintln!(
        "Negligible pixels (<0.001): {} ({:.1}%)",
        negligible_count, negligible_pct
    );
    eprintln!("=========================\n");
}

/// Save framebuffer as PNG.
fn save_framebuffer_to_png(
    framebuffer: &FrameBuffer,
    path: &std::path::Path,
) -> Result<(), RenderError> {
    let mut img = ImageBuffer::new(framebuffer.width, framebuffer.height);

    for y in 0..framebuffer.height {
        for x in 0..framebuffer.width {
            let pixel = framebuffer.get(x, y);
            let srgb = pixel.to_srgb_u8();
            img.put_pixel(x, y, Rgb(srgb));
        }
    }

    img.save(path)?;
    Ok(())
}

/// Save debug layers for pipeline inspection.
fn save_debug_layers(
    config: &Config,
    scene: &Scene,
    camera_frame: &crate::camera::CameraFrame,
    master_seed: u64,
    width: u32,
    height: u32,
    base_output: &std::path::Path,
) -> Result<(), RenderError> {
    let params = PhysicsParams::new(
        scene.black_hole.mass,
        scene.accretion_disk.inner_radius,
        scene.accretion_disk.outer_radius,
        scene.accretion_disk.rotation_velocity,
    );

    let ray_config = RayMarchConfig {
        max_steps: config.rendering.max_ray_steps,
        adaptive: config.rendering.adaptive_steps,
        min_step: 0.01,
        max_step: 0.5,
        error_tolerance: 1e-3,
        max_dphi: 0.10,
        max_dr: 0.42,
        max_disk_crossings: 3,
    };

    // Debug layers are diagnostics: clean physical parameters, no turbulence
    // or spiral structure, so the geodesics are what you are looking at.
    let shader_params = DiskShaderParams {
        temperature_profile: TemperatureProfile::ShakuraSunyaev,
        emissivity_profile: EmissivityProfile::PowerLaw { exponent: -2.0 },
        inner_temperature_k: 4_800.0,
        brightness_scale: 2.0,
        doppler_factor: 1.0,
        redshift_factor: 1.0,
        beaming_factor: 1.0,
        turbulence_strength: 0.0,
        spiral_strength: 0.0,
    };

    let stem = base_output
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("frame");
    let parent = base_output.parent().unwrap_or(std::path::Path::new("."));

    // Layer 1: Background only (starfield)
    eprintln!("Rendering debug layer: background...");
    let mut bg_buffer = FrameBuffer::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let ndc_x = (2.0 * (x as f32 + 0.5) / width as f32 - 1.0)
                * camera_frame.aspect
                * camera_frame.tan_half_fov;
            let ndc_y = (1.0 - 2.0 * (y as f32 + 0.5) / height as f32) * camera_frame.tan_half_fov;
            let ray = camera_frame.generate_ray(ndc_x, ndc_y);

            let starfield_pixel = render_starfield_only(ray, scene, x, y, master_seed);
            bg_buffer.set(x, y, starfield_pixel);
        }
    }
    save_layer(
        &bg_buffer,
        parent.join(format!("{}_1_background.png", stem)),
    )?;

    // Layer 2: Black hole shadow only
    eprintln!("Rendering debug layer: shadow...");
    let mut shadow_buffer = FrameBuffer::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let ndc_x = (2.0 * (x as f32 + 0.5) / width as f32 - 1.0)
                * camera_frame.aspect
                * camera_frame.tan_half_fov;
            let ndc_y = (1.0 - 2.0 * (y as f32 + 0.5) / height as f32) * camera_frame.tan_half_fov;
            let ray = camera_frame.generate_ray(ndc_x, ndc_y);

            let pixel = trace_ray(
                ray,
                scene,
                &params,
                &ray_config,
                &shader_params,
                x,
                y,
                0.0,
                master_seed,
            );
            // Shadow = black where captured, white where escaped
            let lum = 0.2126 * pixel.r + 0.7152 * pixel.g + 0.0722 * pixel.b;
            let shadow_pixel = if lum < 0.001 {
                Pixel::BLACK
            } else {
                Pixel::WHITE
            };
            shadow_buffer.set(x, y, shadow_pixel);
        }
    }
    save_layer(
        &shadow_buffer,
        parent.join(format!("{}_2_shadow.png", stem)),
    )?;

    // Layer 3: Accretion disk only (no lensing, direct view only)
    eprintln!("Rendering debug layer: disk...");
    let mut disk_buffer = FrameBuffer::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let ndc_x = (2.0 * (x as f32 + 0.5) / width as f32 - 1.0)
                * camera_frame.aspect
                * camera_frame.tan_half_fov;
            let ndc_y = (1.0 - 2.0 * (y as f32 + 0.5) / height as f32) * camera_frame.tan_half_fov;
            let ray = camera_frame.generate_ray(ndc_x, ndc_y);

            let pixel = render_disk_only(ray, scene, &params, &ray_config, x, y, master_seed);
            disk_buffer.set(x, y, pixel);
        }
    }
    save_layer(&disk_buffer, parent.join(format!("{}_3_disk.png", stem)))?;

    // Layer 4: Lensing visualization (ray deflection angles)
    eprintln!("Rendering debug layer: lensing...");
    let mut lens_buffer = FrameBuffer::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let ndc_x = (2.0 * (x as f32 + 0.5) / width as f32 - 1.0)
                * camera_frame.aspect
                * camera_frame.tan_half_fov;
            let ndc_y = (1.0 - 2.0 * (y as f32 + 0.5) / height as f32) * camera_frame.tan_half_fov;
            let ray = camera_frame.generate_ray(ndc_x, ndc_y);

            let deflection = compute_deflection(ray, &params, &ray_config);
            let intensity = (deflection / std::f32::consts::PI).clamp(0.0, 1.0);
            lens_buffer.set(x, y, Pixel::new(intensity, intensity, intensity));
        }
    }
    save_layer(&lens_buffer, parent.join(format!("{}_4_lensing.png", stem)))?;

    // Layer 5: Relativistic shading only (Doppler + redshift, no turbulence)
    eprintln!("Rendering debug layer: shading...");
    let mut shade_buffer = FrameBuffer::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let ndc_x = (2.0 * (x as f32 + 0.5) / width as f32 - 1.0)
                * camera_frame.aspect
                * camera_frame.tan_half_fov;
            let ndc_y = (1.0 - 2.0 * (y as f32 + 0.5) / height as f32) * camera_frame.tan_half_fov;
            let ray = camera_frame.generate_ray(ndc_x, ndc_y);

            let pixel = trace_ray(
                ray,
                scene,
                &params,
                &ray_config,
                &shader_params,
                x,
                y,
                0.0,
                master_seed,
            );
            shade_buffer.set(x, y, pixel);
        }
    }
    save_layer(
        &shade_buffer,
        parent.join(format!("{}_5_shading.png", stem)),
    )?;

    // Layer 6: Disk intersection map (crossing locations and order)
    //
    // Colors each pixel by how many times its ray crossed the disk plane:
    //   black  = 0 crossings (captured or escaped without hitting disk)
    //   red    = 1 crossing  (direct view of disk front)
    //   green  = 2 crossings (first lensed image: rear side over the top)
    //   blue   = 3 crossings (second lensed image: rear side below)
    //   white  = 4+ crossings (photon-ring region)
    //
    // This makes the gravitational lensing structure explicit: the shadow is
    // black, the direct disk is red, and the lensed halo appears as
    // green/blue bands above and below the black hole.
    eprintln!("Rendering debug layer: crossing map...");
    let mut crossing_buffer = FrameBuffer::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let ndc_x = (2.0 * (x as f32 + 0.5) / width as f32 - 1.0)
                * camera_frame.aspect
                * camera_frame.tan_half_fov;
            let ndc_y = (1.0 - 2.0 * (y as f32 + 0.5) / height as f32) * camera_frame.tan_half_fov;
            let ray = camera_frame.generate_ray(ndc_x, ndc_y);

            let crossings = trace_ray_crossings(ray, &params, &ray_config);
            let pixel = match crossings.len() {
                0 => Pixel::BLACK,
                1 => Pixel::new(1.0, 0.0, 0.0), // red: front of disk
                2 => Pixel::new(0.0, 1.0, 0.0), // green: first lensed image
                3 => Pixel::new(0.0, 0.0, 1.0), // blue: second lensed image
                _ => Pixel::WHITE,              // photon-ring region
            };
            crossing_buffer.set(x, y, pixel);
        }
    }
    save_layer(
        &crossing_buffer,
        parent.join(format!("{}_6_crossing_map.png", stem)),
    )?;

    // Layer 7: Ray path visualization
    //
    // Shows the ray's path length (number of integration steps taken before
    // termination). Long paths near the photon sphere appear bright, revealing
    // the photon ring as a bright band just outside the shadow edge.
    eprintln!("Rendering debug layer: ray paths...");
    let mut path_buffer = FrameBuffer::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let ndc_x = (2.0 * (x as f32 + 0.5) / width as f32 - 1.0)
                * camera_frame.aspect
                * camera_frame.tan_half_fov;
            let ndc_y = (1.0 - 2.0 * (y as f32 + 0.5) / height as f32) * camera_frame.tan_half_fov;
            let ray = camera_frame.generate_ray(ndc_x, ndc_y);

            let (steps, captured) = trace_ray_path_info(ray, &params, &ray_config);
            // Normalize by max_steps; captured rays are shown dark (0)
            let intensity = if captured {
                0.0
            } else {
                (steps as f32 / ray_config.max_steps as f32).clamp(0.0, 1.0)
            };
            // Use a warm colormap: dark -> red -> yellow -> white
            let pixel = warm_colormap(intensity);
            path_buffer.set(x, y, pixel);
        }
    }
    save_layer(
        &path_buffer,
        parent.join(format!("{}_7_ray_paths.png", stem)),
    )?;

    Ok(())
}

/// Trace a ray and return (step_count, was_captured) for path visualization.
fn trace_ray_path_info(
    ray: crate::math::Ray,
    params: &PhysicsParams,
    config: &RayMarchConfig,
) -> (u32, bool) {
    use crate::physics::geodesic::{GeodesicConfig, GeodesicResult};
    use crate::physics::integrate_null_geodesic_orbital;

    let geodesic_config: GeodesicConfig = (*config).into();
    let mut steps = 0u32;
    let mut crossings: heapless::Vec<crate::physics::DiskCrossing, 4> = heapless::Vec::new();

    let result =
        integrate_null_geodesic_orbital(ray, params, &geodesic_config, &mut crossings, |_step| {
            steps += 1;
            true
        });

    let captured = matches!(result, GeodesicResult::Captured { .. });
    (steps, captured)
}

/// Warm colormap: black -> dark red -> red -> orange -> yellow -> white.
fn warm_colormap(t: f32) -> Pixel {
    let t = t.clamp(0.0, 1.0);
    // Piecewise ramp through red, orange, yellow, white
    let r = if t < 0.25 { t / 0.25 } else { 1.0 };
    let g = if t < 0.25 {
        0.0
    } else if t < 0.75 {
        (t - 0.25) / 0.5
    } else {
        1.0
    };
    let b = if t < 0.75 { 0.0 } else { (t - 0.75) / 0.25 };
    Pixel::new(r, g, b)
}

/// Render starfield only (for debug layer).
fn render_starfield_only(
    ray: crate::math::Ray,
    scene: &Scene,
    x: u32,
    y: u32,
    master_seed: u64,
) -> Pixel {
    use crate::renderer::cpu::ray_march::hash_direction;
    use crate::rng::LcgRng;

    let starfield = &scene.starfield;
    let seed = hash_direction(ray.direction)
        ^ starfield.seed as u32
        ^ (x << 16)
        ^ y
        ^ (master_seed as u32);
    let mut star_rng = LcgRng::new(seed as u64);

    if star_rng.next_u32() % 10000 > (starfield.density * 10000.0) as u32 {
        return Pixel::BLACK;
    }

    let (temp_min, temp_max) = match starfield.color_distribution {
        crate::scene::ColorDistribution::Blackbody { temp_range_k } => temp_range_k,
        crate::scene::ColorDistribution::Uniform => (2000.0, 10000.0),
    };
    let temp = temp_min + star_rng.next_f32() * (temp_max - temp_min);
    let (r, g, b) = crate::physics::blackbody_to_rgb(temp);

    let twinkle = (star_rng.next_f32() * 0.01).sin() * 0.3 + 0.7;

    let mag = starfield.magnitude_range.0
        + star_rng.next_f32() * (starfield.magnitude_range.1 - starfield.magnitude_range.0);
    let brightness = 10.0_f32.powf(-mag / 2.5);

    Pixel::new(r, g, b) * brightness * twinkle
}

/// Render disk only (direct view, no lensing).
fn render_disk_only(
    ray: crate::math::Ray,
    scene: &Scene,
    params: &PhysicsParams,
    _config: &RayMarchConfig,
    x: u32,
    y: u32,
    master_seed: u64,
) -> Pixel {
    use crate::renderer::cpu::disk_shader::{
        DiskShaderParams, EmissivityProfile, TemperatureProfile, shade_disk,
    };

    // Simple ray-disk intersection (no GR)
    let origin = ray.origin;
    let dir = ray.direction;

    // Disk is at y=0, check if ray crosses it
    if dir.y.abs() < 1e-6 {
        return Pixel::BLACK; // Parallel to disk plane
    }

    let t = -origin.y / dir.y;
    if t <= 0.0 {
        return Pixel::BLACK; // Behind camera
    }

    let hit_pos = origin + dir * t;
    let radius = (hit_pos.x * hit_pos.x + hit_pos.z * hit_pos.z).sqrt();

    if !params.is_in_disk(radius) {
        return Pixel::BLACK;
    }

    // Use disk shader
    let shader_params = DiskShaderParams {
        temperature_profile: TemperatureProfile::ShakuraSunyaev,
        emissivity_profile: EmissivityProfile::PowerLaw { exponent: -2.0 },
        inner_temperature_k: 4_800.0,
        brightness_scale: 2.0,
        doppler_factor: 1.0,
        redshift_factor: 1.0,
        beaming_factor: 1.0,
        turbulence_strength: 0.0,
        spiral_strength: 0.0,
    };

    // For direct-view disk (no lensing), photon direction is -Y (from disk toward camera)
    let photon_dir = Vec3::new(0.0, -1.0, 0.0);

    shade_disk(
        radius,
        hit_pos,
        &scene.accretion_disk,
        params,
        &shader_params,
        0.0,
        Some(x),
        Some(y),
        photon_dir,
        master_seed,
    )
}

/// Compute approximate deflection angle for lensing visualization.
fn compute_deflection(
    ray: crate::math::Ray,
    params: &PhysicsParams,
    config: &RayMarchConfig,
) -> f32 {
    use crate::physics::geodesic::GeodesicConfig;
    use crate::physics::integrate_null_geodesic_orbital;

    let geodesic_config: GeodesicConfig = (*config).into();
    let initial_dir = ray.direction;
    let mut final_dir = ray.direction;
    let mut crossings: heapless::Vec<crate::physics::DiskCrossing, 4> = heapless::Vec::new();

    let _ =
        integrate_null_geodesic_orbital(ray, params, &geodesic_config, &mut crossings, |step| {
            final_dir = step.direction;
            true
        });

    // Angle between initial and final direction
    let dot = initial_dir.dot(final_dir).clamp(-1.0, 1.0);
    dot.acos()
}

/// Save a layer to PNG.
fn save_layer(framebuffer: &FrameBuffer, path: std::path::PathBuf) -> Result<(), RenderError> {
    let mut img = ImageBuffer::new(framebuffer.width, framebuffer.height);

    for y in 0..framebuffer.height {
        for x in 0..framebuffer.width {
            let pixel = framebuffer.get(x, y);
            let srgb = pixel.to_srgb_u8();
            img.put_pixel(x, y, Rgb(srgb));
        }
    }

    img.save(path)?;
    Ok(())
}
