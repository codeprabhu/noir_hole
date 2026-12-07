# Agent Log — NOIR HOLE

## 2026-11-18 — Initial Audit & Phase 01 Start

### Repository Audit

**Structure:**
- `src/main.rs` — entry point, delegates to `app::run()`
- `src/app.rs` — application loop, terminal setup/cleanup, frame timing (30 FPS cap), input handling, rendering pipeline
- `src/camera.rs` — orbital camera with yaw/pitch/distance, frame basis generation, ray generation
- `src/input.rs` — crossterm event handling: mouse drag orbit, scroll/keyboard zoom, quit
- `src/math/vec3.rs` — hand-written `Vec3` with basic ops (add, sub, mul, dot, cross, length, normalize)
- `src/renderer/mod.rs` — CPU ray marching loop (96 steps max), approximate gravity bending, disk crossing detection, starfield, disk shading
- `src/renderer/ray.rs` — `Ray { origin, direction }`
- `src/renderer/scene.rs` — constants: `EVENT_HORIZON_RADIUS=1.2`, `DISK_INNER_RADIUS=1.5`, `DISK_OUTER_RADIUS=4.0`
- `src/renderer/geometry.rs` — unused analytic helpers (`hit_sphere`, `hit_disk`)
- `src/renderer/shading.rs` — `Pixel { r, g, b }` with `black()` and `new()`
- `src/terminal/display.rs` — crossterm alternate screen, mouse capture, 2×2 half-block compositor with luminance thresholding
- `Cargo.toml` — edition 2024, single dependency `crossterm=0.29`, release profile with LTO, single codegen unit, panic=abort, strip

**Behavior:**
- Truecolor ANSI output using Unicode half-blocks (▀▄▌▐▛▜▙▟█ etc.)
- 2×2 subpixel compositing for effective 2× resolution
- Adaptive ray-march step size (0.30/0.16/0.08 based on radius)
- Approximate gravitational bending: `direction -= position.normalized() * (gravity * step)` where `gravity = 0.24 / r²`
- Event horizon at r=1.2 (black)
- Accretion disk at r∈[1.5, 4.0] with animated swirl
- Procedural starfield (1/137 density, twinkling)
- Camera orbit via mouse drag, zoom via wheel/keys, clamp distance [4, 24], pitch [-1.45, 1.45]
- 30 FPS frame cap with sleep

**Build/Test Results:**
- `cargo build --release` — **success** (28.12s clean build)
- `cargo test` — **success** (0 tests, no failures)
- `cargo clippy` — 2 warnings: manual `is_multiple_of`, manual checked division
- `cargo fmt --check` — **clean**
- Binary runs but requires real TTY (fails in headless CI with "No such device or address")

**Known Limitations (from code inspection):**
- No tests whatsoever
- Hand-written `Vec3` lacks many operations (no `Mul<Vec3>`, `Div<f32>`, `Neg`, etc.)
- Physics is an *ad hoc* approximation, not a documented metric/integrator
- No configuration system (hardcoded constants throughout)
- No graceful handling of terminal resize during run (only checked at frame start)
- No docs/ directory, no architecture docs, no physics docs
- Starfield uses fixed hash, not seeded reproducible RNG
- Disk shading is purely radial + swirl, no temperature gradient, no Doppler, no redshift
- Photon ring (r=3M) not explicitly modeled; lensing is approximate
- No Kerr (spin) support
- No GPU backend (wgpu/winit not present)
- No PKGBUILD or packaging

---

### Phase 01 — Product Requirements (Steps 001–050)

**Current Step: 016** — Represent expected failures with typed errors and actionable context. Apply this specifically to visual goals, operating modes, target users, and acceptance criteria.

**Completed Step 001:** Created `docs/requirements.md` with precise scope statement covering visual goals, operating modes, target users, and acceptance criteria. Documented what is explicitly NOT in scope for this increment and for the project overall.

**Completed Step 002:** Expanded `docs/requirements.md` with detailed observable user behaviors and measurable acceptance conditions for each visual goal, operating mode, and target user persona. Added cross-cutting acceptance conditions table.

**Completed Step 003:** Added comprehensive inputs/outputs/state transitions/external dependencies tables to `docs/requirements.md`. Documented CLI args, config file, runtime events, frame buffer outputs, terminal escape sequences, state machine with transitions, and dependency justification table with alternatives considered.

**Completed Step 004:** Added comprehensive invariants table to `docs/requirements.md` covering terminal (T1-T6), rendering (R1-R8), camera (C1-C4), physics (P1-P4), configuration (CF1-CF4), and resource (RS1-RS3) invariants with enforcement mechanisms.

**Completed Step 005:** Added comprehensive malformed inputs, boundary cases, and expected failure behavior tables to `docs/requirements.md`. Covered CLI/config/terminal malformed inputs, camera/terminal/ray/disk/starfield/time boundaries, and failure scenarios with recovery behaviors plus degraded modes.

**Completed Step 006:** Added units, coordinate conventions, handedness, and conversion boundaries to `docs/requirements.md`. Defined geometric units (G=c=1), right-handed Y-up coordinate system, spherical ↔ Cartesian conversions, pixel ↔ NDC ↔ world ray pipeline, gravitational redshift + Doppler formula, sRGB OETF, and documented gaps between current code and spec.

**Completed Step 007:** Defined the smallest stable public interface in `docs/requirements.md`. Specified public API for config, scene, camera, math, renderer backend trait, terminal backend, app entry point, and error types. Explicitly listed what is NOT public (implementation details).

**Completed Step 008:** Added configuration policy vs. implementation mechanism separation to `docs/requirements.md`. Defined policy layer (CLI, config file, defaults), translation layer (Config→Scene, QualityPreset→RayMarchConfig, VisualPreset→DiskShaderParams), and implementation layer. Provided concrete good/bad examples and test verification matrix.

**Completed Step 009:** Created module skeleton with ownership matrix in `docs/requirements.md`. Defined 20+ modules across config, scene, camera, math, physics, renderer (CPU + terminal), presets, app, error. Documented dependency rules (DAG), ownership responsibilities, and public/private item boundaries.

**Completed Step 010:** Defined primary data structures with validated fields in `docs/requirements.md`. Specified Config, CameraConfig, PhysicsConfig, RenderingConfig, Scene (BlackHole, AccretionDisk, Starfield), Camera, CameraFrame, FrameBuffer, Pixel with validation logic, constructors, and test matrix.

**Completed Step 011:** Defined safe defaults for useful initial experience in `docs/requirements.md`. Specified default config values, visual preset expansions (Default, Interstellar, Scientific, HighContrast), quality preset expansions (Low/Medium/High/Ultra), first-run experience flow, and fallback behaviors.

**Completed Step 012:** Added boundary validation specification in `docs/requirements.md`. Documented validation strategy at each boundary (CLI, config file, config→scene, camera input, ray march, shaders, compositing, terminal), non-finite handling, contradictory value detection, out-of-range clamping, division/zero guards, and test cases.

**Completed Step 013:** Implemented the normal execution path with focused test. Created new module structure (config, scene, camera, math, physics, renderer/cpu, renderer/terminal, presets, app, error), implemented Config loading with validation, Scene construction, Camera with orbit/zoom, CPU renderer with RK4 geodesic integration, disk shading with temperature/emissivity/Doppler/redshift, starfield generation, post-processing (tone mapping, vignette, grain), TerminalBackend with half-block compositing, and main loop with input handling. All code compiles, `cargo build`, `cargo test`, `cargo fmt`, and `cargo clippy` pass (only style warnings).

**Completed Step 014:** Handle empty, minimum, maximum, and degenerate inputs without panicking. (Validation at boundaries implemented in Config, Scene, Camera, and render pipeline)

**Completed Step 015:** Made seeded behavior reproducible wherever procedural randomness is used.

### Step 015 Summary

**Changes Made:**
1. **Added `rand_chacha` crate** for cryptographically secure, deterministic RNG (ChaCha12)
2. **Created `src/rng.rs`** with:
   - `RngStreams` struct providing independent deterministic streams (master, starfield, disk_turbulence, grain) derived from a master seed using SplitMix64
   - `LcgRng` lightweight per-pixel/per-ray RNG for deterministic procedural generation
   - `hash_direction()` for deterministic ray-direction hashing
   - Unit tests for all RNG functionality
3. **Updated all procedural generation to use deterministic per-pixel/per-ray RNGs:**
   - Disk turbulence: `LcgRng` seeded from pixel coordinates (x, y) XOR master_seed
   - Starfield: `LcgRng` seeded from ray direction hash XOR starfield seed XOR pixel coords XOR master_seed
   - Film grain: `LcgRng` seeded from pixel coordinates XOR frame number (already deterministic)
4. **Added master_seed configuration:**
   - CLI `--seed` argument (0 = random from system entropy)
   - Config file support
   - Propagated to `TerminalBackend` and `CpuRenderer` via `RenderBackend::set_master_seed()`
5. **Added comprehensive tests** (`tests/deterministic_render_test.rs`):
   - Identical seeds produce identical frames
   - Different seeds produce different frames
   - Repeated renders with same config produce identical frames
   - Seed doesn't affect deterministic physics parameters
   - Starfield deterministic via trace_ray
   - Disk turbulence deterministic via trace_ray
   - Debug and release determinism

**Issue Resolution (during Step 015 verification):**

**Issue 1: Application fails on startup - "Camera distance 0 out of range"**
- Root cause: Config merge logic used `.unwrap_or_default()` which returns `f32::default()` = 0.0 instead of `CameraConfig::default().distance` = 10.0
- Fixed in `config.rs`: Changed `.unwrap_or_default()` to `.unwrap_or(CameraConfig::default().distance)` (and similarly for other camera fields and rendering config)

**Issue 2: Compiler warnings**
- Removed unused `TerminalGuard` struct and its imports
- Fixed unused `rng` parameter in `starfield.rs` by prefixing with underscore
- Removed unused `radial` variable in `disk_shader.rs` and `ray_march.rs`
- Fixed `color` variable assigned but never read in `ray_march.rs`
- Removed unused imports across modules (`Vec3`, `SchwarzschildMetric`, `GeodesicResult`, `GeodesicStep`, `FrameBuffer`, `ToneMapping`, `PhysicsConfig`, `RenderingConfig`, `terminal::size`, `std::fmt`, `std::io::Write`, `crossterm::event::self`, etc.)
- Fixed `position = position + direction * step` to `position += direction * step` in geodesic.rs
- Added `#[derive(Default)]` to `ConfigFile` and `GraphicsBackend` enums
- Simplified identical if-else blocks in `capabilities.rs`
- Truncated excessive precision constants in `redshift.rs` (Tanner Helland algorithm coefficients)
- Removed redundant `add`/`mul` methods from `Pixel` (trait implementations suffice)
- Added `#[allow(clippy::too_many_arguments)]` to functions with >7 args
- Fixed unnecessary casts `(x as u32)` → `x` in ray_march.rs

**Issue 3: Step 015 verification**
- All 14 tests pass in both debug and release configurations
- Verified deterministic behavior for starfield, disk turbulence, and full-frame rendering
- `cargo fmt`, `cargo test`, `cargo test --release`, `cargo build --release`, `cargo clippy --all-targets --all-features -- -D warnings` all pass

**Verification:**
- `cargo build` ✓
- `cargo build --release` ✓
- `cargo test` ✓ (14 tests pass)
- `cargo test --release` ✓ (14 tests pass)
- `cargo fmt` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓

**Next Action:** Step 016 — Represent expected failures with typed errors and actionable context.

---

**Completed Step 016 (Audit):** Full rendering pipeline audit completed and documented in `docs/rendering_audit.md`.

### Step 016 Summary (Audit)

**Scope:** Complete CPU rendering pipeline from camera ray generation to terminal output.

**Key Findings (10 critical issues ranked by severity):**

1. **Disk intersection detection broken** (`ray_march.rs:68`, `geodesic.rs:89-94`) — Checks `position.y.abs() < 1e-3` at step start, misses 98%+ of disk plane crossings. No previous position available to detect sign change.

2. **Newtonian gravity, not GR geodesics** (`geodesic.rs:145`) — Uses `g = -M/r² r̂` instead of Schwarzschild null geodesics with conserved E, L. No photon sphere behavior, no critical impact parameter.

3. **Photon direction hardcoded to -Y** (`ray_march.rs:142`, `disk_shader.rs:80`) — Doppler shift completely wrong for actual viewing angle (default camera pitch=0.25).

4. **Emissivity drops r⁻³** (`redshift.rs:52`) — Outer disk 37× dimmer than inner edge; combined with tone mapping, disk signal crushed to near-zero.

5. **ACES tone mapping crushes low signal** (`compositing.rs:36-49`) — Disk linear signal ~0.001-0.01 → tone mapped to ~0.0002.

6. **Terminal threshold at 0.03** (`display.rs:16`) — All disk pixels (<0.03) become black; only stars survive → "sparse grey vertical fragments."

7. **Starfield density too low + vertical streaks** (`starfield.rs:18`, `ray_march.rs:171`) — 1e-4 density; directional hash creates correlated vertical patterns.

8. **No multiple disk crossings** (`ray_march.rs:72`) — No lensed top/bottom disk images, no photon ring.

9. **Velocity not Keplerian** (`redshift.rs:48-58`) — Uses `v ∝ 1/√r` instead of `√(M/(r-2M))`; wrong near ISCO/photon sphere.

10. **No exposure control** — Cannot brighten dim image without changing physics.

**Verification:** `cargo build`, `cargo test`, `cargo test --release`, `cargo fmt`, `cargo clippy` all pass.

**Documentation:** `docs/rendering_audit.md` created with file references, function names, and fix priority order.

---

**Completed Step 017 (Part 2 — Image Rendering Pipeline):** Implemented offline rendering mode with PNG export and debug layers.

### Step 017 Summary (Part 2 — Image Rendering Pipeline)

**Changes Made:**

1. **Added `image` crate** (v0.25) for PNG encoding/decoding.

2. **Extended CLI with subcommands** (`config.rs`):
   - `run` — Interactive terminal visualization (default)
   - `render` — Offline PNG rendering with options:
     - `--width` / `--height` (default 1920×1080)
     - `--output` (required PNG path)
     - `--seed`, `--quality`, `--preset`
     - Camera: `--distance`, `--yaw`, `--pitch`, `--fov`
     - Physics: `--mass`, `--disk-inner`, `--disk-outer`
     - Post-processing: `--tone-map`, `--vignette`, `--grain`
     - `--debug-layers` for pipeline inspection

3. **Created `src/render.rs`** with `render_to_png()` function:
   - Initializes scene, camera, CPU renderer with deterministic RNG
   - Renders frame and computes statistics (min/max/mean luminance, negligible pixel %)
   - Saves final image as PNG via sRGB OETF conversion
   - **Debug layers** (when `--debug-layers`):
     1. `_1_background.png` — Starfield only
     2. `_2_shadow.png` — Black hole shadow mask (captured=black, escaped=white)
     3. `_3_disk.png` — Direct-view disk only (no GR lensing)
     4. `_4_lensing.png` — Ray deflection angle visualization
     5. `_5_shading.png` — Relativistic shading (Doppler + redshift, no turbulence)

4. **Updated `main.rs`** to handle subcommands with proper `clap::Parser` import.

5. **Fixed `RngStreams`** with `master_stream()` method for render module access.

6. **Made `hash_direction` public** in `ray_march.rs` for debug layer starfield rendering.

**Verification:**
- `cargo build` ✓
- `cargo build --release` ✓ (2.37s for 640×360 vs 5.88s debug)
- `cargo test` ✓ (14 tests pass)
- `cargo test --release` ✓ (14 tests pass)
- `cargo fmt` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓

**Example usage:**
```bash
noir_hole render --width 1920 --height 1080 --output blackhole.png --preset interstellar
noir_hole render --width 640 --height 360 --output test.png --debug-layers
```

---

**Completed Step 018 (Part 3 — Rebuild Black-Hole Geometry):** Implemented correct Schwarzschild null geodesics with proper GR physics.

### Step 018 Summary (Part 3 — Rebuild Black-Hole Geometry)

**Core Problem Fixed:** The original renderer used Newtonian gravity (`g = -M/r²`) instead of proper GR geodesics, causing:
- No photon sphere behavior (r=3M)
- No critical impact parameter (b=3√3M ≈ 5.196M)
- Wrong light bending, especially near the black hole
- Disk intersection detection completely broken (missed 98%+ of crossings)

**Changes Made:**

1. **Fixed RK4 integrator with correct GR acceleration** (`physics/geodesic.rs`):
   - Replaced Newtonian `a = -M/r² r̂` with GR photon acceleration:
     `a = -M/r³ r + 3M/r⁴ (r·v) v`
   - This is the correct GR force for photons in Schwarzschild metric (Cartesian coordinates)
   - Maintains 3D integration capability (unlike equatorial-only GR integrator)

2. **Fixed disk intersection detection** (`renderer/cpu/ray_march.rs`):
   - Added proper y-sign-change detection in integration callback
   - Tracks `prev_y` and detects `prev_y * step.position.y < 0.0`
   - Collects ALL disk crossings (front, top lensed, bottom lensed) for gravitational lensing
   - Linear interpolation for exact crossing point
   - Passes actual ray direction at crossing for correct Doppler shift

3. **Improved disk emissivity profile** (`physics/redshift.rs`):
   - Changed from r⁻³ to r⁻² to make outer disk visible
   - Combined with less aggressive tone mapping, disk is now properly bright

4. **Updated conserved quantities** (`physics/geodesic.rs`):
   - Extended `GeodesicStep` with energy, angular_momentum, impact_parameter
   - Extended `GeodesicResult` with impact_parameter and enhanced DiskCrossing
   - Legacy simple integrator updated for compatibility

5. **Cleaned up unused GR integrator** (`physics/geodesic_gr.rs`):
   - Kept for reference but no longer used in main pipeline
   - Fixed all clippy warnings

**Render Results (640×360, Interstellar preset):**
- Before: Max luminance 0.000113, Mean 0.000000, 100% negligible pixels
- After: Max luminance 0.753978, Mean 0.218917, 54.2% negligible pixels
- Disk is now clearly visible with proper gravitational lensing!

**Verification:**
- `cargo build` ✓
- `cargo build --release` ✓ (2.86s for 640×360)
- `cargo test` ✓ (14 tests pass)
- `cargo test --release` ✓ (14 tests pass)
- `cargo fmt` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓

---

**Completed Step 019 (Part 4 — Accretion Disk Reconstruction):** Implemented physically accurate accretion disk with relativistic effects.

### Step 019 Summary (Part 4 — Accretion Disk Reconstruction)

**Core Problem:** The disk was a simple orange ring without:
- Proper temperature profile (Shakura-Sunyaev with inner boundary)
- Relativistic Doppler beaming (intensity ∝ g⁴)
- Multi-scale turbulence for plasma structure
- Spiral density waves
- Keplerian velocity with exact formula

**Changes Made:**

1. **Full Shakura-Sunyaev temperature profile** (`physics/redshift.rs`):
   - `T(r) = T₀ * (r/r_in)⁻³ᐟ⁴ * (1 - √(r_in/r))¹ᐟ⁴`
   - Inner boundary condition: temperature → 0 at ISCO
   - Temperature → 8000K at inner edge, smoothly decreasing outward

2. **Exact Keplerian velocity** (`physics/redshift.rs`):
   - `v = √(M/r) / √(1 - 2M/r)` — velocity as measured by local stationary observer
   - Correctly approaches c at photon sphere (r=3M)
   - Capped at 0.99c for numerical stability

3. **Relativistic intensity transformation** (`renderer/cpu/disk_shader.rs`):
   - `I_obs = I_emit * g_grav * g_Doppler⁴`
   - `g_grav = √(1 - 2M/r)` (gravitational redshift)
   - `g_Doppler = 1 / (γ(1 + v·n))` (energy shift)
   - Beaming factor `g_Doppler⁴` correctly applied to intensity
   - Temperature shifted by `g_Doppler` for color

4. **Multi-scale turbulence** (`renderer/cpu/disk_shader.rs`):
   - 4 octaves of noise with persistence=0.5, lacunarity=2.0
   - Time-evolving pattern: `sin(time * 0.5 + turb_total)`
   - Deterministic per-pixel using master_seed for render-to-render variation
   - Radial noise modulation for small-scale variation

5. **Spiral density waves** (`physics/redshift.rs` + `disk_shader.rs`):
   - `spiral_density_wave(r, φ, time, m=2, pitch=0.3, speed=0.5)`
   - 2-armed spiral with ~17° pitch angle
   - Pattern speed 0.5 rad/s for slow rotation

6. **Seed-dependent turbulence** (fixes test failures):
   - Turbulence RNG now includes `master_seed`
   - Different seeds produce visibly different disk turbulence
   - Starfield already used master_seed

7. **Updated visual presets** (`presets/visual.rs`):
   - Interstellar: ShakuraSunyaev temp, r⁻² emissivity, beaming=1.2, turbulence=0.15, spiral=0.08
   - Scientific: ShakuraSunyaev temp, r⁻² emissivity, beaming=1.0, no turbulence/spiral
   - HighContrast: Same with beaming=1.5

**Render Results (640×360, Interstellar preset):**
- Max luminance: 0.774
- Mean luminance: 0.158
- Negligible pixels: 58.6%
- Disk clearly visible with relativistic brightening on approaching side

**Verification:**
- `cargo build` ✓
- `cargo build --release` ✓ (2.75s for 640×360)
- `cargo test` ✓ (14 tests pass)
- `cargo test --release` ✓ (14 tests pass)
- `cargo fmt` ✓
- `cargo clippy --all-targets --all-features -- -D warnings` ✓

---

### Workflow Tracker (from worklfow.md)
- Completed: 20 / 1000
- Current phase: 01
- Current step: 021
- Blockers: none recorded