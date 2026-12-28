# Performance profile — 2026-12-28 (versions 0.4.0 and 0.5.0)

How long a frame takes while the board is being turned, where that time goes,
and what would make it faster.

## How it was measured

- `kicad-3dxplorer <board> --profile report.txt [frames]` turns the board by
  itself as if it were dragged (low-quality "moving" pictures, as when
  dragging), skips the first 20 frames, and writes the mean, median and 90th
  percentile of each part of a frame. `--size WxH` sets the window size.
- `kicad-3dxplorer --bench <board> report.txt` times the 3D renderer alone,
  without a window, with a breakdown of every stage. It also times two fixed
  costs: starting the worker threads and creating new picture buffers.

Machine: Snapdragon X2 Elite Extreme (18 cores), Adreno X2-90 GPU, Windows 11,
"Balanced" power plan. Board: a 619 357-triangle board (STEP models).
Default window 1360 × 860 at 150% scaling, so the 3D view is 1590 × 1134 pixels.

## Results (ms per frame, while turning the board)

| Part of the frame | Component list open | Component list closed |
|---|---:|---:|
| **Whole frame** (median) | **33** | **23** |
| Interface build + layout (sidebar, menus…) | 8.2 | 2.6 |
| 3D picture (software renderer) | 15.3 | 13.6 |
| — project and sort 619k triangles into bands | 5.6 (up to 11.6) | 4.0 |
| — create new output buffers | 1.5 (up to 7.6) | 1.4 |
| — raster stage (all 18 threads) | 6.8 | 5.7 |
| Wrap the picture as a GPUI image | 0.3 | 0.5 |
| Rest of the interface: GPUI prepaint + paint | 3.0 | 0.9 |
| GPU upload, present, next frame | 2.3 | 1.3 |

Raster stage details (summed over all threads): about 50 CPU-ms of triangle
filling and texture sampling, 4.5 of copying out, 1.5 of clearing. The
busiest worker thread takes twice as long as the average one.

Fixed costs measured by `--bench`:
- Starting and joining 18 threads takes 0.5 ms, and this happens twice per
  frame.
- Allocating and touching a new 21 MB set of picture buffers takes 1.2 ms
  normally, with spikes up to 7.6 ms.

## What this means

1. **The renderer's real work is small.** The triangle filling is about
   50 CPU-ms in total, but spread over 18 cores that is about 3 ms. Most of
   the 3D time goes on overheads around that work, not the drawing itself:
   - every frame starts 36 threads;
   - every frame allocates about 35 MB of new memory (picture buffers plus the
     projected-triangle lists), which Windows has to zero and map;
   - all 619 357 triangles are transformed, but only 111 000 (18%) reach the
     screen. The rest are off screen or smaller than a pixel.

   These overheads also cause the big swings from frame to frame (from 6 ms
   to 26 ms for the same view). The Balanced power plan adds to the swings:
   with short bursts of work, idle cores sit at a low clock (1.4 GHz
   measured) and are slow to wake.
2. **The interface costs as much as the 3D view.** The component list
   rebuilds every row, with its buttons, tooltips and translated texts, on
   every frame while turning. That costs about 8 ms per frame, as the
   difference between the two columns shows.
3. **The two run one after the other on one thread.** The interface (about
   11 ms) and the 3D picture (about 15 ms) add up instead of overlapping.
4. **GPUI itself is not the bottleneck.** Uploading the picture to the GPU
   and presenting it takes about 2 ms.

## Proposed optimisations (largest gain first)

1. **Virtualised component list.** Build only the rows that are visible,
   about 20 instead of every component, with GPUI's `uniform_list`, and cache
   the translated texts. Expected gain: about 6–8 ms per frame.
2. **Persistent worker pool and reused buffers.** Keep the threads alive (a
   small pool or `rayon`), and keep the picture, depth, id and triangle
   buffers from one frame to the next. This removes the 36 thread starts and
   about 35 MB of new memory per frame. Expected gain: 3–10 ms, and far
   steadier frame times.
3. **Cull whole components first.** Give each component a bounding box. Skip
   components that are off screen or smaller than a few pixels before
   touching their triangles, and keep a simplified copy of heavy STEP models
   for distant views. This cuts the 82% of transforms that are wasted today.
   Expected gain: 2–5 ms on dense boards.
4. **Draw the 3D picture on a background thread.** The interface would then
   show the latest finished picture and never wait for it, so the frame time
   becomes the larger of the two parts instead of their sum, and
   dragging stays smooth.
5. **Draw front to back, and balance the bands.** Sort components roughly by
   distance so hidden pixels are rejected before texture sampling. Hand out
   smaller pieces of work so that no thread finishes last by a wide margin.
6. **Long term: render on the GPU.** The Adreno GPU could draw this scene in
   well under 2 ms. It would mean drawing the 3D view with a GPU API (for
   example `wgpu`) into a texture shown by GPUI, instead of the software
   rasterizer. It is the biggest change, but the only one that removes the
   ceiling completely.

Together, steps 1–4 should bring a frame on this board from about 33 ms down
to about 8–12 ms (80–120 frames per second) without touching the GPU.

## After the optimisations (version 0.5.0)

All six proposals were carried out:

1. **Virtualised component list.** The list is a `uniform_list` that builds
   only the visible rows. Picking a component in the 3D view scrolls the list
   to it.
2. **Persistent pool and reused buffers.** The renderer uses the `rayon`
   thread pool, keeps its working buffers between frames, and reuses the
   previous picture's memory for the next one.
3. **Component culling and simplified copies.** The scene is split into
   groups of at most 512 triangles, each with a bounding box. Groups that are
   off screen or fall between pixel centres are skipped. Dense flat-shaded
   models get up to three simplified copies (vertex clustering), used only
   for moving pictures when the simplification is smaller than half a pixel.
4. **Background rendering.** The 3D picture is drawn on a background thread.
   The window always shows the latest finished picture and never waits.
5. **Front to back, balanced bands.** Groups are sorted nearest first. The
   picture is cut into many thin bands, and the busiest bands are handed out
   first.
6. **GPU rendering.** A Direct3D 11 renderer (`src/gpu.rs`, `src/gpu.hlsl`)
   draws the same picture on the graphics card: the same lighting, textures
   with levels of detail, see-through pass, edge lines and supersampling. It
   is on by default (**View → Draw with the graphics card**). If the graphics
   card cannot be used, the program falls back to the processor by itself and
   says so. `--cpu` starts with the processor renderer.

### Results

Same machine and board.

| Measurement | 0.4.0 | 0.5.0 (processor) | 0.5.0 (graphics card) |
|---|---:|---:|---:|
| Whole window frame while turning (median) | 33 ms | 8.4 ms | 8.3 ms (120 fps) |
| Interface build + layout | 8.2 ms | 1.25 ms | 1.25 ms |
| Moving picture, 1600 × 1100 | 8.5 ms | 5.0 ms | about 7 ms |
| Still picture, supersampled ×2 | 18.5 ms | 9 ms | about 10 ms |
| Solid with edges | 11.5 ms | 6 ms | about 8 ms |
| Hidden line, moving | 12 ms | 5 ms | about 8 ms |
| Hidden line, still | 24 ms | 12 ms | about 9 ms |
| Wireframe | 15 ms | 5 ms | about 8 ms |

The window frame is now capped by the screen's refresh rate (120 Hz), and
because the 3D picture is drawn in the background, the interface stays smooth
even when a picture takes longer.

On the graphics card most of the time is spent copying the finished picture
back from the card so that the interface can show it, not drawing it. That
is why its time hardly depends on the style or on supersampling.

### Checks

- Processor renderer, 0.4.0 against 0.5.0 exports: solid identical; hidden
  line 0.25% of pixels differ (sub-pixel line positions only).
- Graphics card against processor: component ids agree on 99.99% of pixels;
  depth differs by a median of 5.5e-7 (relative). Visible differences are
  sub-pixel shifts of edge lines.
- Simplified copies against the exact models while moving: 0.02% of pixels
  differ visibly, with 242 670 instead of 594 460 triangles projected.

`--bench` prints all of these comparisons.
