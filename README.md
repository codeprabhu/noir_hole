# Noir Hole

A black-hole visualization engine in Rust with an exact Schwarzschild optical
model at its core. Renders to a terminal or to a PNG file; both share the same
physics and shading, so they cannot drift apart.

![Interstellar preset](screenshots/main.png)

## Usage

Interactive terminal view:

```sh
cargo run --release
```

Offline image (needs no terminal and no window):

```sh
cargo run --release -- render --output blackhole.png --width 1920 --height 1080
```

### Flags

```
--preset <interstellar|scientific|high-contrast|default>
--quality <low|medium|high|ultra>     integration accuracy
--distance <M>  --pitch <rad>  --yaw <rad>  --fov <deg>
--disk-inner <M>  --disk-outer <M>  --mass <M>
--tone-map <none|reinhard|aces|ag-x>
--vignette <0-1>  --grain <0-1>  --exposure <x>
--no-bloom  --bloom-strength <x>  --bloom-threshold <x>
--debug-layers    one PNG per pipeline stage
--seed <n>        0 = random
```

Controls: drag to orbit, wheel or `+`/`-` to zoom, `q` or `Esc` to quit.

## Presets

| Preset | What it is for |
|---|---|
| `interstellar` | The cinematic look: white-gold inner disk falling to amber, strong beaming, restrained plasma structure |
| `scientific` | Neutral exposure, no turbulence or spiral structure — for reading the physics |
| `high-contrast` | Punchier beaming and a flatter radial falloff |
| `default` | Neutral reference |

## Views

| | |
|---|---|
| ![Interstellar](screenshots/main.png) | ![Close-up](screenshots/closeup.png) |
| **Interstellar** — 1920×1080 default | **Close-up** — 35° FOV at 20M |
| ![Face-on](screenshots/face-on.png) | ![Edge-on](screenshots/edge-on.png) |
| **Face-on** — the full disk as a ring | **Edge-on** — the disk as a narrow band |
| ![Scientific](screenshots/scientific.png) | |
| **Scientific** — neutral, no structure | |

## What it models

- **Geodesics.** Null geodesics are integrated in the Schwarzschild orbital
  plane, which conserves energy and angular momentum analytically. The photon
  sphere at r = 3M and the critical impact parameter b = 3√3 M (≈5.196 M) fall
  out of that formulation rather than being approximated.
- **Lensing.** Because E and L are conserved exactly, rays whip around the
  photon sphere and cross the disk plane more than once — which is where the
  lensed arcs above and below the shadow, and the photon ring just outside the
  silhouette, come from.
- **The disk is optically thick**, so only the first crossing along a ray
  contributes. A ray aimed at the upper arc passes through the inner hole and
  strikes the far side once; a ray aimed at the lower shadow strikes the near
  side and stops there.
- **Disk appearance.** A Novak–Thorne-style thin-disk temperature profile with
  the zero-torque inner boundary, Keplerian rotation, gravitational redshift,
  and relativistic beaming proportional to g⁴ — so the approaching side is
  both bluer and brighter than the receding side.
- **Structure.** Plasma turbulence and a spiral density wave, anchored to the
  disk's own polar grid and advected azimuthally, so orbiting the camera
  carries the pattern around the black hole rather than leaving it painted to
  the screen.
- **Background.** Sampled along the gravitationally bent escape direction, so
  stars are lensed too. A steep magnitude distribution with a wide
  colour-temperature spread, deterministic from the seed.
- **Post-processing.** HDR radiance, exposure, filmic tone mapping, bloom,
  vignette, grain. Each stage can be disabled on its own.

Units are geometric (G = c = 1), so M = 1 puts the horizon at r = 2, the photon
sphere at 3, and the ISCO at 6. This is an Interstellar-inspired visualization,
not a claim of exact general relativity.

## Terminal rendering

The terminal traces exactly one ray per half-block subpixel — one framebuffer
column per terminal column, two framebuffer rows per terminal row — so a
100×30 terminal needs only 2900 rays per frame and uses all of them.

## Measured silhouette

`--debug-layers` writes a shadow layer that classifies every ray by its
geodesic fate rather than by pixel darkness, so the silhouette can be measured
directly. For the default view at 1920×1080:

| | |
|---|---|
| Captured by the horizon | 12.65% of rays |
| Struck the disk | 45.99% |
| Escaped to the background | 41.36% |
| Shadow bbox | 578 × 575 px |
| Aspect | 1.005 (a circle is 1.000) |
| Area / bbox | 0.789 (a circle is 0.785) |
| Centroid | (959, 539) against an image centre of (960, 540) |

## Performance

Ray-parallel on all cores. 1920×1080 at High quality renders in roughly
1.6 s on 16 cores, and 720p in about 0.7 s. Quality controls integration
accuracy (progress bounds per step), not just a step ceiling, so the low tier
is still correct, just coarser.

## Building

```sh
cargo build --release
```

Requires Rust 2024 edition. No GPU, and no system libraries beyond a working
terminal for the interactive mode.