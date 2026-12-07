# Noir Hole

A black-hole visualization engine in Rust with an exact Schwarzschild optical
model at its core. Renders to a terminal or to a PNG file; there is no
separate physics or shading path for the two, so they cannot drift apart.

## Usage

Interactive terminal view:

```sh
cargo run --release
```

Offline image (needs no terminal and no window):

```sh
cargo run --release -- render --output blackhole.png --width 1920 --height 1080
```

### Common flags

```
--preset <interstellar|scientific|high-contrast|default>
--quality <low|medium|high|ultra>     integration accuracy
--distance <M>  --pitch <rad>  --yaw <rad>  --fov <deg>
--disk-inner <M>  --disk-outer <M>  --mass <M>
--tone-map <none|reinhard|aces|agx>
--vignette <0-1>  --grain <0-1>  --exposure <x>
--no-bloom  --bloom-strength <x>  --bloom-threshold <x>
--debug-layers    one PNG per pipeline stage
--seed <n>        0 = random
```

Controls in the terminal: drag to orbit, wheel or `+`/`-` to zoom, `q` or
`Esc` to quit.

`--debug-layers` writes one PNG per pipeline stage. The shadow layer classifies
each ray by its geodesic fate (captured, escaped, struck the disk) rather than
by pixel darkness, so the silhouette can be measured and its fill ratio checked
against a circle without the background leaking in.

## What it models

- **Geodesics.** Null geodesics are integrated in the Schwarzschild orbital
  plane, which conserves energy and angular momentum analytically. The photon
  sphere at r = 3M and the critical impact parameter b = 3√3 M (≈5.196 M)
  fall out of that formulation rather than being approximated.
- **Lensing.** Because E and L are conserved exactly, rays whip around the
  photon sphere and cross the disk plane more than once, which is where the
  lensed arcs above and below the shadow, and the photon ring just outside
  the silhouette, come from.
- **The disk is optically thick**, so only the first crossing along a ray
  contributes. This is what keeps the lensed images honest: a ray aimed at the
  upper arc passes through the inner hole and strikes the far side once,
  while a ray aimed at the lower shadow strikes the near side and stops there.
- **Disk appearance.** A Novak–Thorne-style thin-disk temperature profile
  with the zero-torque inner boundary, Keplerian rotation, gravitational
  redshift, and relativistic beaming proportional to g^4 — so the approaching
  side is both bluer and brighter than the receding side.
- **Structure.** Plasma turbulence and a spiral density wave, both anchored
  to the disk's own polar grid and advected azimuthally, so orbiting the
  camera carries the pattern around the black hole instead of leaving it
  painted to the screen.
- **Background.** Sampled along the gravitationally bent escape direction, so
  stars are lensed too. A steep magnitude distribution with a wide
  colour-temperature spread, deterministic from the seed.
- **Post-processing.** HDR radiance, exposure, filmic tone mapping, bloom,
  vignette, grain. Each stage can be disabled on its own.

Units are geometric (G = c = 1), so M = 1 puts the horizon at r = 2, the
photon sphere at 3, and the ISCO at 6. The renderer is an Interstellar
inspired visualization, not a claim of exact general relativity.

## Performance

Ray-parallel on all cores. At 1920x1080 the default (High) quality renders
in roughly 1.6 s on 16 cores, and 720p in about 0.7 s. The terminal traces
exactly one ray per half-block subpixel, so a 100x30 terminal needs only
2900 rays per frame and runs comfortably at the target frame rate. Quality
controls integration accuracy (progress bounds per step), not just a step
ceiling, so the low tier is still correct, just coarser.

## Building

```sh
cargo build --release
```

Requires Rust 2024 edition. No GPU, no system libraries beyond a working
terminal for the interactive mode.
