# Path tracers: evaluation

This note compares the path tracer built into KiCad 3Dxplorer (0.11.0) with
other path tracers and ray-tracing interfaces that could take its place. All
of them were measured or checked on the development machine on 2026-12-30.

## Machine and test scene

- Snapdragon X2 Elite Extreme, Adreno X2-90 graphics, Windows 11 on ARM64.
- Board: the KFM main board, 672,496 triangles once its 3D models are loaded.
- Two cameras: the full board view, and a close-up of an SO-8 package
  (`--camera 200,25,9,74.5,104.5`).
- Picture size 1600 × 1000.
- The triangles were written with `--dump-triangles`, so every engine saw the
  same geometry from the same camera.

## What the graphics card offers

A small probe built with wgpu 30 listed the features of each graphics
interface:

| Feature | Direct3D 12 | Vulkan |
|---|---|---|
| Hardware ray queries | no | **yes** |
| Bindless texture arrays | yes | yes |
| Half-precision floats | no | yes |
| Subgroup operations | no | yes |
| Largest storage buffer | — | 1 GiB |

Hardware ray tracing is therefore available only through Vulkan on this
graphics card. The current path tracer uses Direct3D 11 compute shaders and
cannot reach it.

## Results

The time is for a pass that sends one ray from the camera and one shadow
ray, unless stated otherwise.

| Engine | Full view | Close-up | Notes |
|---|---|---|---|
| **Built-in** (D3D11 compute, CWBVH from obvhs) | 53 ms | 212 ms | about 60 and 15 million rays/s; with 4 bounces 81 and 375 ms per sample |
| **wgpu + Vulkan hardware ray queries** (test program) | **0.9 ms** | **2.0 ms** | about 3,760 and 1,590 million rays/s; building the acceleration structure takes 65–68 ms; the picture was checked and is correct |
| **Rust3D 0.3.0** path tracer, Vulkan (hardware) | — | — | the graphics driver stops answering ("device lost"); its own benchmark fails the same way |
| **Rust3D 0.3.0** path tracer, Direct3D 12 (software) | — | ~30 s per 64 samples | correct picture, all grey (no board materials through OBJ); needs its denoiser switched off |

Hardware ray queries are about 60–100 times faster than the built-in
traversal. Rust3D's software path is no faster than the built-in one, and
its hardware path does not run on this graphics card.

## Other engines considered

| Engine | Why it does not fit |
|---|---|
| Rust3D (eedali) | Whole 3D application, not a library; the denoiser (Open Image Denoise) has no Windows ARM64 build; the x64 build needs AVX2; hardware path crashes on Adreno |
| Intel Embree 4 | Processor only on Windows; no Windows ARM64 build; its GPU path needs Intel graphics (SYCL) |
| Intel Open Image Denoise 2 | No Windows ARM64 build |
| NVIDIA OptiX, pbrt-v4 (GPU), GPU-Raytracer | Need NVIDIA graphics (CUDA/OptiX) |
| AMD HIP RT, Radeon ProRender | Need AMD graphics, or are no longer developed |
| Mitsuba 3 | LLVM or CUDA back ends; large Python-oriented system |
| Bevy Solari | Ray-traced lighting on wgpu ray queries, but tied to the whole Bevy engine |
| kajiya | Vulkan ray tracing, no longer developed (last change 2024) |
| three-d | Rasteriser only |

## Recommendation

1. Keep the built-in Direct3D 11 path tracer as the fallback: it runs on
   every graphics card with Direct3D 11 and on Windows for x64 and ARM64.
2. Add a second path tracer that uses **wgpu with Vulkan hardware ray
   queries** when the graphics card supports them. The ray tracing is done
   by the graphics driver (no hand-written traversal), and the measurements
   show it would bring a 256-sample picture from tens of seconds down to
   well under a second.
3. Do not adopt Rust3D or the other engines: none of them runs reliably on
   Windows ARM64 with Adreno graphics, and the ones that run are not faster.

## Developer options used for these tests

| Option | Use |
|---|---|
| `--dump-triangles <board\|-> <file>` | Write the camera and every triangle of the scene to a binary file (little-endian `f32`: eye, right, up, forward, focal length for 1600 × 1000, then a `u32` triangle count and 9 numbers per triangle) |
| `KX_PT_BOUNCES` environment variable | Number of light bounces of the built-in path tracer (default 4) |
