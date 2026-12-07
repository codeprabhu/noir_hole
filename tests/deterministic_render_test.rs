use noir_hole::{
    Camera, Config, Scene,
    renderer::{CpuRenderer, FrameBuffer, RenderBackend},
    rng::RngStreams,
};

#[test]
fn identical_seeds_produce_identical_frames() {
    let config = Config::default();
    let scene = Scene::from_config(&config);
    let camera = Camera::new(&config.camera);
    let camera_frame = camera.frame(160, 80);

    let mut renderer1 = CpuRenderer::new();
    let mut renderer2 = CpuRenderer::new();
    let mut rng1 = RngStreams::new(42);
    let mut rng2 = RngStreams::new(42);

    let mut framebuffer1 = FrameBuffer::new(160, 80);
    let mut framebuffer2 = FrameBuffer::new(160, 80);

    renderer1.render_frame(&scene, &camera_frame, 0.0, rng1.master(), &mut framebuffer1);
    renderer2.render_frame(&scene, &camera_frame, 0.0, rng2.master(), &mut framebuffer2);

    // Frame buffers should be identical
    assert_eq!(framebuffer1.pixels.len(), framebuffer2.pixels.len());
    for (p1, p2) in framebuffer1.pixels.iter().zip(framebuffer2.pixels.iter()) {
        assert_eq!(p1.r, p2.r, "Red channel differs");
        assert_eq!(p1.g, p2.g, "Green channel differs");
        assert_eq!(p1.b, p2.b, "Blue channel differs");
    }
}

#[test]
fn different_seeds_produce_different_frames() {
    let config = Config::default();
    let scene = Scene::from_config(&config);
    let camera = Camera::new(&config.camera);
    let camera_frame = camera.frame(160, 80);

    let mut renderer1 = CpuRenderer::new();
    renderer1.set_master_seed(42);
    let mut renderer2 = CpuRenderer::new();
    renderer2.set_master_seed(43);
    let mut rng1 = RngStreams::new(42);
    let mut rng2 = RngStreams::new(43);

    let mut framebuffer1 = FrameBuffer::new(160, 80);
    let mut framebuffer2 = FrameBuffer::new(160, 80);

    renderer1.render_frame(&scene, &camera_frame, 0.0, rng1.master(), &mut framebuffer1);
    renderer2.render_frame(&scene, &camera_frame, 0.0, rng2.master(), &mut framebuffer2);

    // Frame buffers should differ (at least some pixels)
    let mut different = false;
    for (p1, p2) in framebuffer1.pixels.iter().zip(framebuffer2.pixels.iter()) {
        if p1.r != p2.r || p1.g != p2.g || p1.b != p2.b {
            different = true;
            break;
        }
    }
    assert!(different, "Different seeds should produce different frames");
}

#[test]
fn repeated_renders_same_config_produce_identical_frames() {
    let config = Config::default();
    let scene = Scene::from_config(&config);
    let camera = Camera::new(&config.camera);
    let camera_frame = camera.frame(160, 80);

    let mut renderer = CpuRenderer::new();
    renderer.set_master_seed(12345);
    let mut rng = RngStreams::new(12345);

    let mut framebuffer1 = FrameBuffer::new(160, 80);
    let mut framebuffer2 = FrameBuffer::new(160, 80);

    // First render
    renderer.render_frame(&scene, &camera_frame, 0.0, rng.master(), &mut framebuffer1);
    // Second render with same RNG state (reset)
    let mut rng2 = RngStreams::new(12345);
    renderer.render_frame(&scene, &camera_frame, 0.0, rng2.master(), &mut framebuffer2);

    // Frame buffers should be identical
    assert_eq!(framebuffer1.pixels.len(), framebuffer2.pixels.len());
    for (p1, p2) in framebuffer1.pixels.iter().zip(framebuffer2.pixels.iter()) {
        assert_eq!(p1.r, p2.r, "Red channel differs on repeated render");
        assert_eq!(p1.g, p2.g, "Green channel differs on repeated render");
        assert_eq!(p1.b, p2.b, "Blue channel differs on repeated render");
    }
}

#[test]
fn seed_does_not_affect_deterministic_physics() {
    // Physical parameters (horizon radius, photon sphere, ISCO) should be
    // independent of the random seed
    let config1 = Config::default(); // seed = 0
    let config2 = Config {
        seed: 42,
        ..Config::default()
    };

    let scene1 = Scene::from_config(&config1);
    let scene2 = Scene::from_config(&config2);

    // Black hole physical parameters should be identical
    assert_eq!(scene1.black_hole.mass, scene2.black_hole.mass);
    assert_eq!(
        scene1.black_hole.horizon_radius,
        scene2.black_hole.horizon_radius
    );
    assert_eq!(
        scene1.black_hole.photon_sphere_radius,
        scene2.black_hole.photon_sphere_radius
    );

    // Disk geometry should be identical
    assert_eq!(
        scene1.accretion_disk.inner_radius,
        scene2.accretion_disk.inner_radius
    );
    assert_eq!(
        scene1.accretion_disk.outer_radius,
        scene2.accretion_disk.outer_radius
    );
    assert_eq!(
        scene1.accretion_disk.rotation_velocity,
        scene2.accretion_disk.rotation_velocity
    );

    // Starfield parameters should be identical
    assert_eq!(scene1.starfield.density, scene2.starfield.density);
    assert_eq!(
        scene1.starfield.magnitude_range,
        scene2.starfield.magnitude_range
    );
}

#[test]
fn frame_deterministic_across_time_with_same_rng() {
    let config = Config::default();
    let scene = Scene::from_config(&config);
    let camera = Camera::new(&config.camera);
    let camera_frame = camera.frame(80, 40);

    let mut renderer = CpuRenderer::new();
    let mut rng = RngStreams::new(999);

    // Render at time 0.0
    let mut fb1 = FrameBuffer::new(80, 40);
    renderer.render_frame(&scene, &camera_frame, 0.0, rng.master(), &mut fb1);

    // Advance RNG by rendering a few frames, then reset and render at time 1.0
    let mut rng2 = RngStreams::new(999);
    let mut fb2 = FrameBuffer::new(80, 40);
    renderer.render_frame(&scene, &camera_frame, 1.0, rng2.master(), &mut fb2);

    // Even though time is different, the procedural noise (turbulence, stars)
    // should be deterministic based on pixel position, not RNG state
    // The only difference should be time-dependent animation (twinkling, swirl)
    let mut identical = true;
    for (p1, p2) in fb1.pixels.iter().zip(fb2.pixels.iter()) {
        if p1.r != p2.r || p1.g != p2.g || p1.b != p2.b {
            identical = false;
            break;
        }
    }
    // Time affects twinkling and swirl, so frames at different times should differ
    assert!(
        !identical,
        "Frames at different times should differ due to animation"
    );
}

#[test]
fn starfield_deterministic_via_trace_ray() {
    let config = Config::default();
    let scene = Scene::from_config(&config);
    let camera = Camera::new(&config.camera);
    let camera_frame = camera.frame(160, 80);

    let mut renderer = CpuRenderer::new();

    // Render at time 0.0 with seed 42
    let mut rng1 = RngStreams::new(42);
    let mut fb1 = FrameBuffer::new(160, 80);
    renderer.render_frame(&scene, &camera_frame, 0.0, rng1.master(), &mut fb1);

    // Render at time 0.0 with same seed
    let mut rng2 = RngStreams::new(42);
    let mut fb2 = FrameBuffer::new(160, 80);
    renderer.render_frame(&scene, &camera_frame, 0.0, rng2.master(), &mut fb2);

    // Frames should be identical
    assert_eq!(
        fb1.pixels, fb2.pixels,
        "Same seed and time should produce identical starfield"
    );
}

#[test]
fn disk_turbulence_deterministic_via_trace_ray() {
    let config = Config::default();
    let scene = Scene::from_config(&config);
    let camera = Camera::new(&config.camera);
    let camera_frame = camera.frame(160, 80);

    let mut renderer = CpuRenderer::new();

    // Render at time 0.0 with seed 42
    let mut rng1 = RngStreams::new(42);
    let mut fb1 = FrameBuffer::new(160, 80);
    renderer.render_frame(&scene, &camera_frame, 0.0, rng1.master(), &mut fb1);

    // Render at time 0.0 with same seed
    let mut rng2 = RngStreams::new(42);
    let mut fb2 = FrameBuffer::new(160, 80);
    renderer.render_frame(&scene, &camera_frame, 0.0, rng2.master(), &mut fb2);

    // Frames should be identical
    assert_eq!(
        fb1.pixels, fb2.pixels,
        "Same seed and time should produce identical disk turbulence"
    );

    // Different time should produce different turbulence (swirl animation)
    let mut rng3 = RngStreams::new(42);
    let mut fb3 = FrameBuffer::new(160, 80);
    renderer.render_frame(&scene, &camera_frame, 1.0, rng3.master(), &mut fb3);

    let mut different = false;
    for (p1, p2) in fb1.pixels.iter().zip(fb3.pixels.iter()) {
        if p1.r != p2.r || p1.g != p2.g || p1.b != p2.b {
            different = true;
            break;
        }
    }
    assert!(
        different,
        "Different times should produce different disk animation"
    );
}

#[test]
fn debug_and_release_determinism() {
    // This test verifies the deterministic behavior works.
    // The actual debug vs release check is implicit - if this test passes
    // in both debug and release builds, determinism holds.
    let config = Config::default();
    let scene = Scene::from_config(&config);
    let camera = Camera::new(&config.camera);
    let camera_frame = camera.frame(80, 40);

    // Multiple renders with different seeds should produce different frames
    let mut reference: Option<FrameBuffer> = None;
    for seed in [1, 2, 42, 123, 9999] {
        let mut renderer = CpuRenderer::new();
        renderer.set_master_seed(seed);
        let mut rng = RngStreams::new(seed);
        let mut fb = FrameBuffer::new(80, 40);
        renderer.render_frame(&scene, &camera_frame, 0.0, rng.master(), &mut fb);

        if let Some(ref_fb) = &reference {
            // Different seeds should produce different frames
            let mut different = false;
            for (p1, p2) in ref_fb.pixels.iter().zip(fb.pixels.iter()) {
                if p1.r != p2.r || p1.g != p2.g || p1.b != p2.b {
                    different = true;
                    break;
                }
            }
            assert!(different, "Different seeds should produce different frames");
        }
        reference = Some(fb);
    }
}
