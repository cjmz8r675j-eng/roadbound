# Performance baseline (2026-12-30)

Hardware: Apple M5 Pro, Apple OpenGL 4.1/Metal compatibility renderer. Release profile already uses thin LTO and one codegen unit. Target: 120 FPS and p99 <= 8.33 ms.

Reproduce with `dist/Roadbound Ultra.app/Contents/MacOS/Roadbound Ultra --smoke --benchmark --no-hud`. Hidden 2560x1600 drawable, default ray-traced reflections/wet roads, scripted offline coastal drive; 177 frames with first 20 excluded. Benchmark excludes screenshot capture. Measurements are wall-clock on the main thread; render submission includes driver stalls, total includes swap. There are **no GPU timestamp queries** here, so CPU/GPU split cannot be inferred from these timings alone. This is a short scenario, not the 20-minute sustained acceptance test.

| Run | Average FPS | 1% low FPS | Median | p95 | p99 | Sim p99 | Geometry p99 | Render submission p99 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Baseline, before 30 Hz pedestrian update | 44.1 | 8.0 | 14.13 ms | 70.16 ms | 124.37 ms | 0.14 ms | 1.86 ms | 123.54 ms |
| 30 Hz pedestrians, visually extrapolated | 45.0 | 8.1 | 12.41 ms | 67.65 ms | 123.75 ms | 0.07 ms | 1.88 ms | 123.01 ms |

These single short runs are noisy; the ~1 FPS difference is not evidence of a meaningful gain. CPU simulation is inexpensive in this scene. High submission stalls and overall frame times need GPU profiling before selecting renderer changes. The existing per-pixel fragment-shader ray tracing, 3072² shadow map and full-resolution 2560x1600 rendering are candidates for profiling; do not remove them without quality-preserving alternatives. No screenshots or thermal measurements were taken for this phase. Existing textures: Poly Haven CC0; see README.md for sources.

Pending: GPU timestamps/Metal capture, city/beach/night/rain/streaming scenarios, measured adaptive quality, presets, live performance overlay, 20-minute thermal run, and all remaining visual upgrades in the specification.

## Garage and live-camera update

After the selectable body types and V15-inspired live exterior-camera display, one additional `--smoke --benchmark --no-hud` run at 2560×1600 measured 75.6 average FPS, 18.1 FPS 1% low, 9.39 ms median, 38.58 ms p95, and 55.29 ms p99 (157 measured frames). This is **not** a controlled A/B comparison with the earlier runs: hardware load, thermal state and shader caches varied. The 120 FPS / 8.33 ms p99 target is not met. The cockpit screen traces nearby scene geometry within 32 m and uses a panorama fallback; it does not sample physical cameras. All eight body meshes have automated finite-geometry tests, and SUV/coupe were smoke-rendered. Full per-body collision hulls and independent vehicle interiors remain future work.

## Curved-body revision

The seven original alternative body meshes were built mainly from boxes. They are now generated from curved cross-sections with fixed-size stack tessellation buffers and shared smooth normals. The original coupe geometry is unchanged. The BVH for a selected player's reflection is built once on selection from a coarser version of the same body; visible vehicle panels retain their higher-resolution geometry. The full collision proxy and shared cabin remain approximations.

## Navigation and cockpit screen

With a Times Square coordinate, live OSRM navigation demo, 2560×1600, **ray tracing and HUD disabled**, one short 157-frame smoke benchmark measured 123.4 average FPS, 35.0 FPS 1% low, 7.23 ms median, 17.00 ms p95, and 28.58 ms p99. This is not a controlled A/B or sustained 120 FPS result, and GPU timestamps are unavailable. The cockpit screen adds a local segment-map drawing only when a route is active; full-map, night, wet, VR and thermal benchmarks remain pending.
