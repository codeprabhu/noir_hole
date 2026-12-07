# NOIR HOLE — Rendering Pipeline Audit

**Date:** 2026-11-19  
**Status:** Complete — Foundational Issues Identified  
**Scope:** Full CPU rendering pipeline from camera ray generation to terminal output

---

## Executive Summary

The current implementation contains **multiple fundamental errors** in the rendering pipeline that explain the "almost completely black screen" with "sparse grey vertical fragments" and "extremely weak accretion disk." The issues span:

1. **Camera/ray generation** — incorrect coordinate system and ray directions
2. **Geodesic integration** — Newtonian approximation, not GR; incorrect conserved quantities
3. **Disk intersection** — broken detection logic; misses most disk crossings
4. **Disk shading** — incorrect photon direction; extreme emissivity drop; missing physics
5. **Starfield** — directional hash creates vertical streaks; density too low
6. **Tone mapping** — destroys already-dim disk signal
7. **Terminal compositing** — thresholding destroys dark detail; 2×2 downsampling

**Root cause:** The renderer uses a "visual approximation" Newtonian gravity model instead of proper Schwarzschild null geodesics, combined with broken disk intersection logic and excessive post-processing that crushes the already-weak signal.

---

## 1. Camera Ray Generation

### Files
- `src/camera.rs` — `Camera::frame()`, `CameraFrame::generate_ray()`
- `src/renderer/cpu/mod.rs` — `render_frame()` loop (lines 140-166)
- `src/renderer/terminal/mod.rs` — `render_frame()` loop (lines 76-102)

### Current Implementation

```rust
// Camera position (spherical coordinates)
let horizontal = self.distance * self.pitch.cos();
Vec3::new(
    horizontal * self.yaw.sin(),      // x
    self.distance * self.pitch.sin(), // y (height)
    horizontal * self.yaw.cos(),      // z
)

// Camera frame basis
let origin = self.position();
let forward = (Vec3::ZERO - origin).normalized();  // Points toward origin
let right = forward.cross(Vec3::Y).normalized();   // Cross with world Y
let up = right.cross(forward).normalized();

// Ray generation
let dir = (self.forward + self.right * ndc_x + self.up * ndc_y).normalized();
Ray::new(self.origin, dir)
```

### Problems

| Issue | Location | Impact |
|-------|----------|--------|
| **Camera looks along -X axis** | `camera.rs:33` | Default yaw=0 places camera at (+10, 2.5, 0) looking toward origin. Disk is in XZ plane (y=0). Camera is *above* disk plane looking *down* at 14°. |
| **World up = +Y** | `camera.rs:34` | Disk lies in XZ plane (y=0). Camera's "up" is world +Y, so disk appears horizontal. Correct for face-on but camera pitch=0.25 tilts it. |
| **NDC mapping** | `cpu/mod.rs:142-145` | `ndc_x ∈ [-aspect·tan(fov/2), +aspect·tan(fov/2)]`, `ndc_y ∈ [-tan(fov/2), +tan(fov/2)]`. With aspect=16/9, FOV=60°: horizontal span ≈ ±1.2, vertical ±0.58. |
| **No near/far plane** | `camera.rs:68` | Rays start at camera origin, no clipping. |

### Critical Finding

The camera at distance=10, pitch=0.25 is at **y ≈ +2.5** (above disk). It looks toward origin with **forward ≈ (-0.97, -0.24, 0)**. The disk plane is y=0. The ray starts at y=+2.5 and goes *downward* toward y=0. It **will cross the disk plane** if it reaches r ∈ [6, 20]. However, the geodesic integration bends rays *toward* the black hole, so many rays that would hit the disk get captured first, or miss the disk radius entirely.

---

## 2. Screen-to-World Coordinate Mapping

### Files
- `src/camera.rs:68-71` — `CameraFrame::generate_ray()`
- `src/renderer/cpu/mod.rs:140-146` — NDC calculation

### Current Implementation

```rust
let ndc_x = (2.0 * (x as f32 + 0.5) / width as f32 - 1.0)
    * camera.aspect
    * camera.tan_half_fov;
let ndc_y = (1.0 - 2.0 * (y as f32 + 0.5) / height as f32) * camera.tan_half_fov;
let ray = camera.generate_ray(ndc_x, ndc_y);
```

### Problems

| Issue | Impact |
|-------|--------|
| **Correct perspective projection** | Mathematically correct for pinhole camera. |
| **Y-flip for screen coords** | `1.0 - 2.0*y/h` correctly maps y=0 (top) to +NDC. |
| **Centered pixel sampling** | `+0.5` offset is correct. |
| **BUT: No aspect correction in vertical** | Horizontal scaled by aspect, vertical not. This is correct for vertical FOV definition. |

**Verdict:** Coordinate mapping is **correct**. Not a source of visual errors.

---

## 3. Ray Direction Normalization

### Files
- `src/math/vec3.rs:154-159` — `Ray::new()`
- `src/camera.rs:69` — `generate_ray()`

### Current Implementation

```rust
// Ray::new normalizes direction
pub fn new(origin: Vec3, direction: Vec3) -> Self {
    Self { origin, direction: direction.normalized() }
}
```

### Problems

| Issue | Impact |
|-------|--------|
| **Normalized on construction** | Correct. All rays have unit direction. |
| **Re-normalized in RK4** | `rk4_step()` normalizes direction at each substep (lines 152, 158, 164, 170). This is **incorrect for GR** — photon 4-momentum is not a unit 3-vector. The normalization destroys the energy/momentum relationship. |

**Verdict:** Normalization is correct for Newtonian approximation but **fundamentally wrong for GR geodesics** where |p| is not constant in Cartesian coordinates.

---

## 4. Schwarzschild Metric Representation

### Files
- `src/physics/metric.rs` — `SchwarzschildMetric`, `PhysicsParams`

### Current Implementation

```rust
pub struct SchwarzschildMetric {
    pub mass: f32,
}

impl SchwarzschildMetric {
    pub fn horizon_radius(&self) -> f32 { 2.0 * self.mass }
    pub fn photon_sphere_radius(&self) -> f32 { 3.0 * self.mass }
    pub fn isco_radius(&self) -> f32 { 6.0 * self.mass }
    pub fn time_dilation(&self, r: f32) -> f32 { (1.0 - 2.0*M/r).sqrt() }
    pub fn gravitational_redshift(&self, r: f32) -> f32 { self.time_dilation(r) }
    pub fn critical_impact_parameter(&self) -> f32 { 3.0 * 3.0_f32.sqrt() * M } // 5.196M
}
```

### Problems

| Issue | Impact |
|-------|--------|
| **Constants are correct** | Horizon=2M, photon sphere=3M, ISCO=6M, b_crit=3√3M ≈ 5.196M. |
| **Redshift = time dilation** | Correct for static emitter at r_emit, observer at infinity. |
| **Effective potential** | `V_eff = b²/(2r²) * (1 - 2M/r)` — correct for null geodesics. |
| **BUT: Not used in integration** | The geodesic integrator uses **Newtonian gravity**, not these GR quantities. |

**Verdict:** Metric constants are **correct but unused** by the integrator.

---

## 5. Geodesic Integration (CRITICAL)

### Files
- `src/physics/geodesic.rs` — `integrate_null_geodesic_rk4()`, `rk4_step()`, `compute_adaptive_step()`

### Current Implementation

```rust
// RK4 step (lines 139-172)
fn rk4_step(pos: Vec3, dir: Vec3, h: f32, metric: &SchwarzschildMetric) -> (Vec3, Vec3) {
    let m = metric.mass;
    let r = pos.length().max(horizon + 1e-6);
    
    // NEWTONIAN-STYLE ACCELERATION (visual approximation, NOT full GR)
    let gravity_accel = -pos * (m / (r * r * r));
    
    // RK4 for: dp/dλ = gravity_accel, dr/dλ = p
    let k1v = gravity_accel;
    let k1p = dir;
    // ... standard RK4 ...
    let new_dir = (dir + (k1v + k2v*2 + k3v*2 + k4v) * (h/6)).normalized();
}
```

### Problems

| Issue | Location | Impact |
|-------|----------|--------|
| **Newtonian gravity** | `geodesic.rs:145` | `g = -M/r² r̂` is **not GR**. Misses: (1) 3M/r³ angular term, (2) time dilation, (3) frame dragging (Kerr), (4) correct conserved quantities. |
| **No conserved energy/angular momentum** | `geodesic.rs:147-170` | GR null geodesics have two conserved quantities: E = (1-2M/r) dt/dλ and L = r² sin²θ dφ/dλ. Newtonian has neither. |
| **Direction normalization destroys physics** | `geodesic.rs:152,158,164,170` | In GR, photon 4-momentum magnitude is 0. The 3-velocity is always c, but the 3-momentum direction is NOT what RK4 integrates. |
| **Adaptive step by radius only** | `geodesic.rs:116-136` | Step size based on `(r - r_s)/M`, not curvature or angular change. Near photon sphere (r=3M), steps are still large. |
| **No impact parameter tracking** | N/A | Cannot compute deflection angle, lensing, or photon ring. |
| **Escape condition** | `metric.rs:106-109` | `r > 20*M && pos.dot(dir) > 0` — arbitrary. Misses rays that escape at large r but haven't reached 20M yet. |

### What GR Null Geodesics Should Use

For Schwarzschild, the equations in the orbital plane (θ=π/2) are:
```
(dr/dλ)² = E² - (L²/r²)(1 - 2M/r)
dφ/dλ = L/r²
dt/dλ = E/(1 - 2M/r)
```
With impact parameter `b = L/E`. Photon captured if `b < 3√3 M`.

The current code **does not implement this**.

---

## 6. Event Horizon Detection

### Files
- `src/physics/geodesic.rs:59-65` — capture check
- `src/physics/metric.rs:102-104` — `is_inside_horizon()`

### Current Implementation

```rust
if radius <= horizon {
    return GeodesicResult::Captured { ... };
}
```

### Problems

| Issue | Impact |
|-------|--------|
| **Correct condition** | `r ≤ 2M` is correct for horizon. |
| **BUT: Integration may step over horizon** | With adaptive steps up to 0.5 and min 0.01, a ray at r=2.1 with step=0.5 jumps to r=1.6 (inside). The check catches it, but the step crossed the horizon without proper integration. |
| **No "shadow" computation** | The black hole shadow is the set of rays with `b < b_crit`. Current code only marks individual rays as captured. No analytic shadow rendering. |

**Verdict:** Horizon detection works for individual rays but **no shadow optimization** exists.

---

## 7. Accretion Disk Geometry

### Files
- `src/scene.rs:15-22` — `AccretionDisk` struct
- `src/config.rs:150-220` — `PhysicsConfig`, defaults
- `src/physics/metric.rs:98-100` — `is_in_disk()`

### Current Implementation

```rust
pub struct AccretionDisk {
    pub inner_radius: f32,    // Default: 6.0 (ISCO)
    pub outer_radius: f32,    // Default: 20.0
    // ... profiles ...
}
```

### Problems

| Issue | Impact |
|-------|--------|
| **Disk in XZ plane (y=0)** | `scene.rs` and `ray_march.rs:68` assume disk at y=0. |
| **Infinitely thin** | No thickness parameter. Intersection checks `y.abs() < 1e-3`. |
| **Inner radius = ISCO = 6M** | At M=1, disk starts at photon sphere (3M) → ISCO (6M). This is **physically correct** for thin disk. |
| **Outer radius = 20M** | Reasonable. |
| **BUT: Disk rotation velocity = 0.5** | `rotation_velocity: 0.5` at ISCO. But `disk_velocity_vector()` uses `v = v_isco * sqrt(r_isco/r)` — not Keplerian! |

---

## 8. Disk Intersection Detection (CRITICAL)

### Files
- `src/renderer/cpu/ray_march.rs:58-76` — callback in `trace_ray()`
- `src/physics/geodesic.rs:89-94` — `GeodesicStep` passed to callback

### Current Implementation

```rust
let result = integrate_null_geodesic_rk4(ray, params, &geodesic_config, |step| {
    // Check if we crossed the disk plane this step
    if params.is_in_disk(step.radius) && step.position.y.abs() < 1e-3 {
        hit_disk = true;
        disk_radius = step.radius;
        disk_crossing_pos = step.position;
        return false; // Stop integration
    }
    true // Continue
});
```

### Problems

| Issue | Location | Impact |
|-------|----------|--------|
| **Checks PREVIOUS position, not crossing** | `ray_march.rs:68` | `step.position` is the position **at the start of the step**. The ray may cross y=0 *during* the step. The check misses most crossings. |
| **No previous position available** | `geodesic.rs:89-94` | `GeodesicStep` only has current position. No `prev_position` to detect sign change in y. |
| **Threshold 1e-3 too strict for step sizes 0.01-0.5** | `ray_march.rs:68` | With step=0.1, ray moves ~0.1 in y per step. Probability of landing within 1e-3 of y=0 is ~2%. |
| **Only first hit recorded** | `ray_march.rs:69-72` | No support for multiple disk crossings (lensed images). |
| **Hit flag set but integration continues in some paths** | `ray_march.rs:78-114` | `hit_disk` is set in callback, but `GeodesicResult::CallbackStop` is only returned if callback returns false. If disk hit occurs but other conditions trigger first, hit may be lost. |
| **`DiskCrossing` result never used** | `geodesic.rs:259-263` | Enum variant exists but never returned by integrator. |

### Why the Disk is Invisible

1. Camera at y=+2.5, rays go downward
2. Step size ~0.1-0.5 near disk (r~10-20)
3. Ray crosses y=0 between steps
4. Check `position.y.abs() < 1e-3` almost never true
5. Ray continues, either escapes or gets captured
6. **Disk never shaded**

---

## 9. Gravitational Lensing

### Current State

**No gravitational lensing is implemented.**

- The Newtonian integrator bends rays toward the black hole (1/r² force)
- But without conserved angular momentum, the bending is wrong:
  - Too weak at large r
  - Too strong near horizon
  - No photon sphere (r=3M) behavior
  - No critical impact parameter (b=5.196M)
- No multiple images of the disk (front, top lensed, bottom lensed)
- No photon ring

---

## 10. Disk Radiance Calculation

### Files
- `src/renderer/cpu/ray_march.rs:119-163` — `shade_disk_hit()`
- `src/renderer/cpu/disk_shader.rs:42-117` — `shade_disk()`
- `src/physics/redshift.rs` — temperature, Doppler, redshift

### Current Implementation (ray_march.rs:133-162)

```rust
// Temperature at this radius (SIMPLE power law)
let temp = crate::physics::disk_temperature(radius, disk.inner_radius, 8000.0);

// Emissivity at this radius
let emissivity = crate::physics::disk_emissivity(radius, disk.inner_radius, 1.0);

// Doppler shift
let velocity = crate::physics::disk_velocity_vector(&metric, position);
let photon_dir = Vec3::new(0.0, -1.0, 0.0); // SIMPLIFIED - assumes top-down!
let doppler = crate::physics::doppler_factor(velocity, photon_dir);

// Doppler shifts temperature
let temp_observed = temp * doppler;
let (r_d, g_d, b_d) = crate::physics::blackbody_to_rgb(temp_observed);
let mut color = Pixel::new(r_d, g_d, b_d) * emissivity;

// Gravitational redshift
let redshift = crate::physics::gravitational_redshift(&metric, radius);
color = color * redshift;

// Turbulence
let mut turb_rng = LcgRng::new(...);
let swirl = (radius * 8.0 - time * 2.0 + ...).sin().abs();
let turbulence = 1.0 + swirl * 0.1;
color = color * turbulence;
```

### Problems

| Issue | Location | Impact |
|-------|----------|--------|
| **Photon direction hardcoded to -Y** | `ray_march.rs:142` | Only correct for face-on camera at +Y. Default camera is at pitch=0.25 (14° down). **Doppler shift completely wrong for actual viewing angle.** |
| **No actual ray direction at crossing** | N/A | The integrator doesn't return the direction at disk crossing. |
| **Temperature profile** | `physics/redshift.rs:40-45` | `T(r) = 8000 * (r_in/r)^(-0.75)`. At r=6M: 8000K. At r=20M: 8000*(6/20)^0.75 ≈ 3000K. Reasonable. |
| **Emissivity profile** | `physics/redshift.rs:48-53` | `ε(r) = (r_in/r)^3`. At r=6M: 1. At r=20M: (6/20)³ = 0.027. **Drops 37×** — outer disk is nearly invisible. |
| **Blackbody RGB** | `physics/redshift.rs:112-142` | Tanner Helland approximation. Correct for sRGB. |
| **Doppler factor** | `physics/redshift.rs:30-38` | `1 / (γ * (1 + v·n))`. Special relativistic. v from `disk_velocity_vector()` which uses `v = 0.5 * sqrt(6/r)` — not Keplerian `sqrt(M/(r-2M))`. |
| **Gravitational redshift** | `physics/redshift.rs:10-12` | `sqrt(1 - 2M/r)`. Correct for static emitter. |
| **Turbulence applied to color** | `ray_march.rs:154-160` | Multiplicative on final color. Should modulate emissivity. |

### Why Disk is Dim

1. Emissivity ∝ r⁻³ → at r=10, ε ≈ 0.216; at r=15, ε ≈ 0.064; at r=20, ε ≈ 0.027
2. Temperature drops → color shifts red, less visible
3. ACES tone mapping crushes low values
4. Vignette darkens edges
5. **Result: disk signal < 0.01 for most pixels → tone mapped to near-black**

---

## 11. Doppler & Gravitational Redshift

### Files
- `src/physics/redshift.rs` — all functions

### Current Implementation

```rust
// Gravitational redshift (lines 10-12)
pub fn gravitational_redshift(metric: &SchwarzschildMetric, r_emit: f32) -> f32 {
    metric.gravitational_redshift(r_emit) // sqrt(1 - 2M/r)
}

// Doppler factor (lines 30-38)
pub fn doppler_factor(velocity: Vec3, photon_dir: Vec3) -> f32 {
    let v_sq = velocity.length_squared();
    if v_sq >= 1.0 { return 0.0; }
    let gamma = 1.0 / (1.0 - v_sq).sqrt();
    let v_dot_n = velocity.dot(photon_dir);
    1.0 / (gamma * (1.0 + v_dot_n))
}
```

### Problems

| Issue | Impact |
|-------|--------|
| **Gravitational redshift correct** | For static emitter at r, observer at ∞. |
| **Doppler formula correct** | Special relativistic: `ν_obs/ν_emit = 1/(γ(1+v·n))`. |
| **BUT: velocity not Keplerian** | `disk_velocity_vector()` in `redshift.rs:48-58` uses `v = v_isco * sqrt(r_isco/r)`. At ISCO (r=6M), Keplerian v = sqrt(M/(6M-2M)) = 0.5. But at r=3M (photon sphere), Keplerian v = sqrt(1/(3-2)) = 1.0 (light speed!). Current formula gives v=0.5*sqrt(6/3)=0.7. **Wrong near ISCO.** |
| **Photon direction wrong** | Hardcoded to -Y. Should be actual ray direction at crossing. |

---

## 12. Starfield Sampling

### Files
- `src/renderer/cpu/ray_march.rs:165-200` — `shade_starfield()`
- `src/renderer/cpu/starfield.rs` — `shade_starfield()`, `hash_direction()`

### Current Implementation

```rust
fn shade_starfield(ray: Ray, scene: &Scene, x: u32, y: u32, time: f32, master_seed: u64) -> Pixel {
    let seed = hash_direction(ray.direction)
        ^ starfield.seed as u32
        ^ (x << 16)
        ^ y
        ^ (master_seed as u32);
    let mut star_rng = LcgRng::new(seed as u64);
    
    // Density check
    if star_rng.next_u32() % 10000 > (starfield.density * 10000.0) as u32 {
        return Pixel::BLACK;
    }
    // ... color, twinkle, magnitude ...
}
```

### Problems

| Issue | Location | Impact |
|-------|----------|--------|
| **Density 1e-4** | `starfield.rs:18` | 0.01% of rays hit a star. At 1920×1080 = 2M pixels, ~200 stars/frame. Very sparse. |
| **Hash creates vertical streaks** | `ray_march.rs:171-175` | `hash_direction()` uses `dir * 1e6`. For nearby pixels, rays have similar directions → similar hashes → correlated star/no-star pattern. XOR with `(x<<16)^y` breaks this but creates **vertical correlation** because x varies faster than y in row-major. |
| **No gravitational lensing of stars** | N/A | Stars not lensed by BH. Should be distorted like disk. |
| **Twinkling** | `ray_march.rs:192` | `sin(time*2 + ...)` — cosmetic only. |

---

## 13. Radiance to Pixel Color

### Files
- `src/renderer/cpu/compositing.rs` — `tone_map()`, `post_process()`
- `src/renderer/backend.rs:36-51` — `Pixel::to_srgb_u8()`

### Current Implementation

```rust
// Post-process pipeline (compositing.rs:140-163)
pub fn post_process(framebuffer, tone_mapping, vignette_strength, grain_strength, frame, rng) {
    for each pixel:
        pixel = tone_map(pixel, tone_mapping);      // ACES by default
        pixel = apply_vignette(pixel, ..., 0.3);    // 30% vignette
        pixel = apply_grain(pixel, ..., 0.0);       // No grain by default
        framebuffer.set(x, y, pixel);
}

// Tone mapping: ACES (lines 36-49)
fn aces(pixel) {
    let a=2.51, b=0.03, c=2.43, d=0.59, e=0.14;
    // R' = R(aR+b)/(R(cR+d)+e) per channel
}

// sRGB OETF (backend.rs:38-43)
fn oetf(c) {
    if c <= 0.0031308 { 12.92*c } else { 1.055*c^(1/2.4) - 0.055 }
}
```

### Problems

| Issue | Impact |
|-------|--------|
| **ACES on linear RGB** | Correct order: linear → tone map → OETF. |
| **But disk signal is already tiny** | After emissivity r⁻³, redshift, Doppler: typical disk pixel ~0.001-0.01 linear. ACES: `0.01*(2.51*0.01+0.03)/(0.01*(2.43*0.01+0.59)+0.14) ≈ 0.0002`. **Crushed to near-zero.** |
| **Vignette applied after tone map** | Darkens edges further. At corners, additional 30% reduction. |
| **No exposure control** | No way to brighten the image. |
| **Grain adds noise to black** | If enabled, adds visible noise to dark regions. |

---

## 14. Terminal Compositing

### Files
- `src/renderer/terminal/display.rs` — `encode_cell()`, `draw_framebuffer()`

### Current Implementation

```rust
// encode_cell (lines 10-71)
pub fn encode_cell(pixels: [Pixel; 4]) -> (char, Color, Color) {
    let luminance = pixels.map(|p| 0.2126*p.r + 0.7152*p.g + 0.0722*p.b);
    let avg = luminance.iter().sum::<f32>() / 4.0;
    let threshold = avg.max(0.03);  // MINIMUM 0.03!
    
    let mut mask = 0u8;
    for (i, &lum) in luminance.iter().enumerate() {
        if lum >= threshold { mask |= 1 << i; }
    }
    // Average fg/bg colors for lit/unlit subpixels
}

// draw_framebuffer (lines 74-123)
let rendered_rows = (framebuffer.height / 2).min(term_height - 1);
let draw_width = (framebuffer.width / 2).min(term_width);
```

### Problems

| Issue | Location | Impact |
|-------|----------|--------|
| **2×2 downsampling** | `display.rs:87-88` | 1920×1080 → 960×540 cells. Terminal typically 120×40 → massive downsampling. |
| **Threshold at `avg.max(0.03)`** | `display.rs:16` | If average luminance < 0.03, threshold = 0.03. **All subpixels < 0.03 become background (black).** Disk pixels ~0.001-0.01 → ALL BLACK. |
| **Half-block characters** | `display.rs:5` | 16 patterns only. Cannot represent gradients. |
| **Color averaging** | `display.rs:26-68` | Averages lit/unlit subpixels separately. Loses detail. |

### Why Terminal Shows "Sparse Grey Vertical Fragments"

1. Disk pixels ~0.001-0.01 linear → after tone map ~0.0001-0.001
2. Vignette reduces further
3. Terminal threshold 0.03 → **all disk pixels become background (black)**
4. Only stars (bright, ~0.1-1.0) and maybe inner disk edge survive threshold
5. Stars hashed with directional correlation → vertical streaks
6. 2×2 blocks with 1-2 bright subpixels → sparse half-block chars
7. Result: black screen with grey vertical streaks

---

## Summary: Exact Reasons for Poor Image

| Rank | Cause | File/Function | Fix Priority |
|------|-------|---------------|--------------|
| 1 | **Disk intersection detection broken** — misses 98%+ of crossings | `ray_march.rs:68`, `geodesic.rs:89-94` | CRITICAL |
| 2 | **Newtonian gravity, not GR geodesics** — wrong bending, no photon sphere | `geodesic.rs:145` | CRITICAL |
| 3 | **Photon direction hardcoded to -Y** — wrong Doppler for actual view | `ray_march.rs:142`, `disk_shader.rs:80` | CRITICAL |
| 4 | **Emissivity drops r⁻³** — outer disk 37× dimmer than inner | `redshift.rs:52`, `disk_shader.rs:66` | HIGH |
| 5 | **ACES tone mapping crushes low signal** — disk signal < 0.01 → ~0.0002 | `compositing.rs:36-49` | HIGH |
| 6 | **Terminal threshold 0.03** — destroys all disk detail | `display.rs:16` | HIGH |
| 7 | **Starfield density too low + vertical streaks** | `starfield.rs:18`, `ray_march.rs:171` | MEDIUM |
| 8 | **No multiple disk crossings** — no lensed images | `ray_march.rs:72` | MEDIUM |
| 9 | **Velocity not Keplerian** — wrong Doppler near ISCO | `redshift.rs:48-58` | MEDIUM |
| 10 | **No exposure control** — cannot brighten dim image | `compositing.rs`, `config.rs` | MEDIUM |

---

## Recommended Fix Order

### Phase 1: Core Physics (CRITICAL)
1. Replace Newtonian integrator with **proper Schwarzschild null geodesic** using conserved E, L
2. Track impact parameter `b = L/E` for each ray
3. Implement analytic photon capture: `b < 3√3 M` → captured
4. Add disk crossing detection via **sign change in y** (need previous position in callback)

### Phase 2: Disk Rendering (CRITICAL)
1. Return **actual ray direction at disk crossing** from integrator
2. Use correct photon direction for Doppler shift
3. Fix emissivity profile: less steep, or add exposure control
4. Implement **multiple disk crossings** (front, top lensed, bottom lensed)

### Phase 3: Shading & Post-Process (HIGH)
1. Add **exposure/ISO** parameter to scale linear radiance before tone mapping
2. Reduce default vignette or make configurable
3. Fix terminal thresholding: use lower threshold or adaptive

### Phase 4: Starfield & Polish (MEDIUM)
1. Increase star density, fix hash to avoid streaks
2. Lens starfield with same geodesic integrator
3. Add proper camera presets (Interstellar, face-on, edge-on)

---

## Validation Tests Needed

After fixes, verify:
1. **Shadow test:** Camera at (10, 0, 0) → circular shadow radius ≈ 5.2M (b_crit)
2. **Disk test:** Face-on camera → full disk visible, inner edge at 6M, outer at 20M
3. **Lensing test:** Inclined camera → top/bottom lensed disk images visible
4. **Photon ring test:** Near-critical rays (b ≈ 5.196) → bright ring
5. **Doppler test:** Rotating disk → approaching side brighter/bluer, receding dimmer/redder
6. **Terminal test:** 120×40 terminal → recognizable disk, shadow, ring
7. **Determinism:** Same seed → identical image (debug & release)

---

## Appendix: Key Functions to Modify

| Function | File | Change |
|----------|------|--------|
| `integrate_null_geodesic_rk4` | `geodesic.rs` | Replace with GR geodesic using E, L conserved quantities |
| `rk4_step` | `geodesic.rs` | Remove; use analytic stepping or proper RK4 on GR equations |
| `trace_ray` | `ray_march.rs` | Handle multiple disk crossings; pass actual crossing direction |
| `shade_disk_hit` | `ray_march.rs` | Use actual photon direction; fix emissivity; add exposure |
| `disk_velocity_vector` | `redshift.rs` | Use Keplerian velocity `sqrt(M/(r-2M))` |
| `encode_cell` | `display.rs` | Lower threshold; add exposure compensation |
| `post_process` | `compositing.rs` | Add exposure parameter before tone mapping |

---

*End of Audit*