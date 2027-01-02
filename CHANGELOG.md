# Changelog

All notable changes to KiCad 3Dxplorer are recorded here.

## How versions are numbered

The project follows [Semantic Versioning](https://semver.org/) in the form
`MAJOR.MINOR.PATCH`:

- **MAJOR** — changes that break something existing: command-line options
  removed or renamed, exported files in a different format, behaviour changed
  in an incompatible way.
- **MINOR** — new features that break nothing (a new drawing style, a new
  kind of export, a new section of the interface).
- **PATCH** — bug fixes, speed or appearance improvements without new
  features.

While the MAJOR version is 0 the program is considered in development.

Every released version is marked in Git with an annotated tag `vMAJOR.MINOR.PATCH`
(for example `v0.1.0`) on the commit that carries that number in `Cargo.toml`.
The number also appears in the program's Help menu.

Changes not yet assigned to a version go under "Unreleased".

## Unreleased

## 0.19.0 — 2027-01-02

### Added
- Layer stack view (sidebar **Layer stack**, or `--stack`): the board drawn
  as its layers, to scale from its stackup (or a plain one when the board
  has none): copper layers with their tracks, pads, vias and zone fills,
  insulating layers, solder mask, silkscreen and paste. **Explode**
  (`--explode`) pulls the layers apart; each layer can be hidden, made
  see-through or recoloured, or shown alone and stepped through one after
  another; the components ride on the outer layers.
- Net highlighting (sidebar **Nets**, `--net`): every net with its pad
  count; pick one, or click copper in the view, and its tracks, pads, vias
  and zones light up on every layer, in the ordinary view and in the layer
  stack; a bar over the view shows its pads, vias, track length and layers.
- MCP tools `list_nets`, `highlight_net` and `set_layer_stack`.
- The board reader keeps each track's, pad's, via's and zone's net (KiCad 5
  to 9 net numbers and KiCad 10 net names), blind and buried via spans, and
  the stackup with the designer's layer names.

## 0.18.0 — 2027-01-01

### Fixed
- STEP models that are assemblies exported by SolidWorks (which lists the
  component second in its placements) were drawn without their placement:
  parts whose board offset relies on it, like a Bourns SPM7054 inductor with
  a 57 mm offset, appeared far off the board. The component side is now taken
  from the assembly's own parent/child record.
- STEP models in inches (or metres) were drawn as if in millimetres, e.g. a
  Same Sky MSD-1-A microSD socket came out 0.6 mm wide. The length unit of the
  model is now read and converted.
- A solid listed in more than one representation of a STEP file could be
  placed differently from one run to the next (e.g. a TI QFN standing on its
  edge); the representation placed in the assembly is now always used.
- A footprint whose two 3D model entries end up at the same file (a library
  model that is not installed, found by name as the project's own copy, or
  the same model listed twice) draws that file once, with the entry that
  names it.

### Added
- `--model-info <file>` and `--part-boxes <board> <out.json>`: developer
  options to check model sizes and placement. Checked against KiCad 10's own
  export, part by part: 285 of 288 parts of one board and all comparable
  parts of another agree within 0.15 mm (the rest differ only by solder balls
  of BGA packages, which are not drawn, or by a second library model KiCad 10
  could not find).

## 0.17.0 — 2026-12-31

### Added
- The source code is released under the MIT License (`LICENSE`, also in the
  release zips; `license = "MIT"` in `Cargo.toml`).
- README: a Licence section, a licence badge, and the list of every
  third-party Rust library the program is built with, grouped by the licence
  that applies, written by the new `tools/third_party_licenses.py`.

## 0.16.1 — 2026-12-31

### Changed
- The GitHub repository is now public. The README's badges are read live
  from GitHub (latest release, release build status, downloads) instead of
  a version number written by hand.

## 0.16.0 — 2026-12-31

### Changed
- Menus no longer scroll. The View and Appearance menus group their long
  lists into submenus that open to the side: preset views, drawing style and
  measurements; theme, 3D view background and language. Each submenu's row
  shows the current choice (e.g. "Drawing style: Solid").

### Added
- `--click x,y` and `--hover x,y` with `--screenshot`: pointer actions sent
  to the window before the picture is taken (e.g. to picture an open menu).

## 0.15.0 — 2026-12-31

### Added
- Built-in MCP server for AI agents: `kicad-3dxplorer --mcp [board]` speaks
  the Model Context Protocol on standard input and output, with tools to open
  boards, get board and component information, list components, set the
  view, look, light and visible components, measure, render pictures
  (returned as images, path-traced when on) and export A4 sheets.
- **View → Let AI agents control this window (MCP)** (or `--mcp-window`):
  the MCP tools then act on the open window, through a local connection
  (127.0.0.1 only, with a random key); the status bar shows **MCP**.
- Texts in six languages; README section with Claude Code and Claude
  Desktop setup.

## 0.14.2 — 2026-12-30

### Changed
- README: the libraries list is now a table with each crate's version,
  platforms, licence and use, plus the code, icons, example board and 3D
  models taken from other projects.

## 0.14.1 — 2026-12-30

### Changed
- README: badges (release, builds, platforms, ray tracing, languages),
  screenshots of the example board (window with the lighting panel,
  path-traced close-ups, dark theme with a measurement, A4 sheet) and a
  Download section with the zip for each platform.
- The release check warns when the README's release badge is behind the tag.

## 0.14.0 — 2026-12-30

### Added
- Lighting panel over the 3D view (the **Light** button at its top left):
  choose the kind of light (Studio, Sun, Softbox, Overcast), its strength,
  and its position by dragging a dot on a round pad (centre = overhead, rim =
  low, bottom = the viewer's side). It changes the realistic look and both
  path tracers; changing the light turns the realistic look on.
- `--light kind,strength,azimuth,elevation` (e.g. `sun,1.2,200,30`) sets the
  light from the command line, also for `--export`; `--light-panel` opens the
  panel at start.

## 0.13.0 — 2026-12-30

### Added
- Path tracing on the graphics card's ray-tracing hardware, through wgpu ray
  queries on the graphics interface of the running platform: Vulkan
  (Snapdragon/Adreno, NVIDIA, AMD, Intel), Direct3D 12, or Metal (Apple
  Silicon). On the KFM board, 256 samples take 1.7 s instead of 23 s (full
  view) and 5 s instead of 84 s (close-up) on an Adreno X2-90. Without
  ray-tracing hardware the Direct3D 11 path tracer is used as before.
- The status bar names the engine, e.g. `GPU · RT · Vulkan · Adreno X2-90 GPU`.
- `--rt auto|vulkan|dx12|metal|off` (or `KX_RT`) chooses the graphics
  interface for hardware ray tracing; `KX_RT_DEBUG` and `KX_RT_VIEW` help
  diagnose it.
- On macOS and Linux, path tracing is offered when the graphics card has
  ray-tracing hardware.
- The release workflow also builds a macOS (Apple Silicon) version.

### Fixed
- Switches such as `--realistic` and `--pathtrace` are no longer taken for
  the name of a board to open.

### Changed
- `docs/PATHTRACERS.md`: the earlier measurements were on the example board,
  not the KFM board as stated; results of the new path tracer added.

## 0.12.0 — 2026-12-30

### Added
- `--dump-triangles <board|-> <file>` writes the camera and every triangle of
  the scene to a binary file, so other path tracers can be tested on the same
  geometry.
- The `KX_PT_BOUNCES` environment variable sets the number of light bounces of
  the path tracer (default 4), for testing.
- `docs/PATHTRACERS.md`: measurements of the built-in path tracer against
  Vulkan hardware ray queries (wgpu), Rust3D and a survey of other engines,
  with a recommendation.

## 0.11.0 — 2026-12-30

### Added
- **Path tracing** (View → Path tracing (when still), with the realistic
  look, graphics card only; `--pathtrace`): when the view stops moving it is
  refined into a path-traced picture, with light bouncing between parts
  (up to 4 bounces), true reflections in solder and metal, and soft shadows
  from the key light, adding samples until 256 are averaged; the status bar
  shows the count. Moving the board shows the quick realistic raster again.
  "Save picture" refines the saved picture to the full count.
  - The acceleration structure is a compressed 8-wide BVH (CWBVH) built with
    the [obvhs](https://crates.io/crates/obvhs) library; the GPU traversal
    is adapted from the [Tray Racing](https://github.com/DGriffin91/tray_racing)
    benchmark (MIT/Apache-2.0). Tracing runs in a Direct3D 11 compute
    shader, so it works on any DirectX 11 graphics card, including Adreno.
  - Board holes, hidden parts and see-through parts are respected; object
    ids and depth (picking, measurements) still come from the raster.
  - If the path tracer cannot start, the realistic raster is shown instead.
- `--export --pathtrace [samples]` saves a path-traced picture.

### Not included
- A denoiser: Intel Open Image Denoise has no Windows ARM64 build, so
  pictures are cleaned by averaging samples instead.

## 0.10.0 — 2026-12-30

### Added
- **Realistic look** (View → Realistic look, graphics card only, off by
  default; `--realistic`): lighting worked out at every pixel with
  physically based materials (GGX highlights, Fresnel), a studio around the
  board (bright sky, grey horizon, dark floor, two soft boxes and a strip
  light all round) that metal reflects, and soft shadows from a key light
  fixed above the board (below it when looking at the bottom), with a
  filmic tone curve. Solder is mirror-like, leads and tin are brushed
  metal, gold and plated pads on the board are metal, the solder mask is
  glossy and the silkscreen and chip bodies are matte. The shadow map is
  kept while the board and visibility stay the same; a picture costs about
  3 ms more on the example board. Saved pictures use it too when it is on.

## 0.9.3 — 2026-12-30

### Fixed
- Solder fillets along the long sides of rectangular pads (such as the gold
  pins of the example board's SMD pin headers) showed streaks: each side was
  one long thin strip that smeared the lighting. The pad outlines used for
  solder now have points every 0.15 mm or more (about 24 round a pad), so
  the fillets shade smoothly.

## 0.9.2 — 2026-12-30

### Fixed
- Solder fillets now wet only the metal parts of a component (tin, silver
  or gold-coloured faces of its model). On parts whose body sits on the
  terminals, such as the Murata DFE201610P inductors, the fillet climbed the
  body's side and lay on top of it, showing as dark hatching that flickered
  while the board moved.

### Added
- `--moving` for `--export`: save the quick picture drawn while the board is
  being turned, for comparing it with the still one.

## 0.9.1 — 2026-12-30

### Changed
- More realistic surface-mount solder joints: where a part's 3D model has a
  terminal over the pad (a gull-wing lead's foot, a chip's end cap, a QFN
  pin), the solder forms a concave fillet from the pad's edge up the side of
  the terminal, about two thirds of the way up the foot, as reflowed solder
  wets a lead. Pads without a model keep the rounded mound.

## 0.9.0 — 2026-12-30

### Added
- Parts marked "do not populate" (DNP) are left off the board, as it is
  built: no body, no stand-in, no solder; their holes and pads stay bare.
  **View → Not-fitted parts (DNP)** shows them anyway, fitted and soldered
  like the rest (`--dnp` starts with it on). The component list tags them
  "DNP".

## 0.8.0 — 2026-12-30

### Added
- Solder joints (**View → Solder joints**, on by default): a rounded,
  shiny mound of solder on every surface-mount pad that has solder paste,
  and on through-hole pads a fillet rising to the pin on the soldered side
  plus a thin ring on the component side. Parts marked "do not populate",
  mounting holes, fiducials and board-only footprints get none. Solder
  belongs to its component, so hiding a component or making it see-through
  does the same to its solder. `--no-solder` starts with them off.

## 0.7.2 — 2026-12-30

### Fixed
- A rounded edge on a torus going all the way round (such as the top edge of
  a push button) was guessed as flat, leaving notches and stray lines on the
  button of the example board's SW1. Full rings on tori are now built like
  cylinder walls.
- Full rings (cylinder and cone walls, rounded edges) are now made from the
  points of their two edge circles, joined row by row, so they meet the
  neighbouring faces without hairline gaps and shade evenly.
- Where a curved face is cut on a grid, the points added along its edges
  now lie on the same straight segments as the neighbouring face's edge,
  instead of on the curve, which left hairline gaps between faces.
- B-spline faces are now trimmed by their edges instead of always drawing
  the whole patch (points on the edges are placed on the patch by a search
  and Newton refinement; if that fails, the whole patch is drawn as before).

## 0.7.1 — 2026-12-30

### Fixed
- STEP surfaces of linear extrusion (a curve pushed along a direction, such
  as the walls of raised lettering) are now read instead of being guessed as
  flat. The guess filled the inside of curved letters with stray triangles,
  which showed as hatching and slivers on the numbers of the example board's
  DIP switch (SW4).

## 0.7.0 — 2026-12-30

### Changed
- New example board: the **TinyTapeout 4+ Demoboard** by Pat Deegan
  (Psychogenic Technologies, Apache 2.0), from KiCad 10's demo projects,
  with 299 components. It replaces CM5 MINIMA, several of whose 3D models
  were never published and showed as blocks or not at all. It comes with
  every 3D model it shows, including the standard KiCad ones, so it looks
  complete without KiCad installed; see
  `assets/sample/tinytapeout-demo/NOTICE.md`. Older unpacked examples are
  removed.
- The component list leaves out artwork placed as footprints (logos, text
  labels: no pads and no 3D model).

### Added
- Model paths in KiCad's `:ALIAS:path` form are understood.
- A model that cannot be found where the board says is looked for by file
  name in the board's own folder (boards moved from another computer, or
  carrying copies of their models).

### Fixed
- Long references in the component list wrapped onto several lines and
  overlapped the rows below; they now stay on one line and end in "…", and
  the reference column fits the board's references. The same for the title
  of the component details panel.
- Parts whose fabrication drawing is only a pin-1 dot got a needle-thin
  stand-in body sticking out of the board; such parts now get a body from
  their courtyard or pads.
- Parts whose 3D models the designer hid (for example, not fitted) got a
  stand-in body; they now show none, as in KiCad.

## 0.6.0 — 2026-12-29

### Added
- A real example board: **CM5 MINIMA REV3**, an open hardware carrier board
  for the Raspberry Pi Compute Module 5 by Pierluigi Colangeli
  (CERN-OHL-S-2.0), with 112 components and its own 3D models. It opens at startup and
  from **File → Open example board**. The board and its models are carried
  inside the program and unpacked on first use into the user's local
  application data folder; see `assets/sample/CM5_MINIMA_REV3/NOTICE.md`.
  The Help menu credits the design and its licence. If the example cannot be
  unpacked, the small drawn board of earlier versions is shown instead.

### Fixed
- A board opened through a relative path (for example from the command
  line) could not find the 3D models in its own folder (`${KIPRJMOD}`), so
  they were drawn as plain blocks.

## 0.5.2 — 2026-12-28

### Added
- GitHub automation: pushing a version tag (`vMAJOR.MINOR.PATCH`) builds the
  program for Windows x64 and ARM64, checks that the tag matches the version
  in `Cargo.toml`, draws the sample board as a quick test, and publishes a
  GitHub release with both zip files, their checksums, and that version's
  notes from this changelog. It can also be run by hand for an existing tag.

## 0.5.1 — 2026-12-28

### Fixed
- VRML models that list a shape's faces before its points, or its colour
  after its geometry (as KiCad StepUp exports do), were built from the wrong
  points and showed black spikes; they now load correctly.
- Curved STEP faces (cylinders, cones, tori, spheres) were cut into long thin
  slivers that wound around the part and cut through it, giving streaks and
  swirls on capacitor cans. They are now cut on a grid that follows the
  surface, with less than half as many triangles.
- STEP surfaces of revolution (rounded edges of capacitors and similar) are
  now read instead of being guessed as flat.

### Changed
- Smooth shading: curved surfaces are lit from a normal at each corner
  (averaged over neighbouring faces that meet at less than 32°), on both the
  processor and the graphics card, so round parts no longer show every facet.

## 0.5.0 — 2026-12-28

### Added
- Graphics card renderer (Direct3D 11) that draws the same picture as the
  processor renderer, including textures, see-through components, edge lines
  and supersampling. It is on by default, can be switched off in
  **View → Draw with the graphics card**, and falls back to the processor by
  itself if the graphics card cannot be used. The status bar shows which one
  is drawing.
- `--cpu` to start with the processor renderer, and `--gpu` to make
  `--export` pictures on the graphics card.
- `--bench` now also compares the graphics card with the processor, and the
  simplified models with the exact ones.

### Changed
- The 3D picture is drawn on a background thread; the interface shows the
  latest finished picture and never waits for it.
- The component list builds only the rows on screen, and scrolls to a
  component picked in the 3D view.
- The processor renderer keeps its threads (`rayon`) and buffers between
  frames, skips groups of triangles that are off screen or too small to
  cover a pixel, uses simplified copies of dense models while moving, draws
  near things first, and balances work better between threads.
- A frame while turning a large board now takes about 8 ms instead of 33 ms.
  See `docs/PERFORMANCE.md`.

## 0.4.0 — 2026-12-28

### Added
- `--profile <report.txt> [frames]`: turns the board by itself as if dragged
  and reports the mean, median and 90th percentile of each part of a frame:
  interface build and layout, each renderer stage, image wrapping, GPUI
  paint, GPU upload and present.
- `--size <width>x<height>` sets the window size (for repeatable profiles).
- The renderer records the time of each stage (edge lines, projection and
  sorting, buffer allocation, raster; per-thread clear, triangles,
  see-through pass, lines, downsampling; busiest against average worker).
  `--bench` now prints this breakdown, plus the cost of starting the worker
  threads and of creating new picture buffers.
- `docs/PERFORMANCE.md`: the profile of a 619k-triangle board and a ranked
  list of proposed optimisations.

## 0.3.2 — 2026-12-28

### Changed
- New `README.md` describing the program, how to build and use it, the
  command-line options and the project layout.
- All project documentation is now in English: this changelog, the package
  description, the comments in `Cargo.toml` and the remaining Italian code
  comments.
- The default output names of the command-line exports are now English:
  `--export` writes `view.png` and `--sheet` writes `sheet.pdf` when no file
  name is given.

## 0.3.1 — 2026-12-28

### Changed
- New program icon: a green board in perspective with a chip and an orbit,
  on a blue rounded square. It is built into the .exe (File Explorer,
  taskbar, Alt+Tab) and shown in the title bar. Drawn by
  `tools/make_icon.py` (simplified versions for 16–32 pixels).
- The .exe shows product name, description and version in its Windows
  properties.

## 0.3.0 — 2026-12-28

### Added
- Each component can be shown or hidden (eye in the component list and
  "Visible" switch in the component card).
- Variable opacity per component (slider from 0 to 100%): the component
  becomes transparent and shows what is behind it; in the line styles it also
  shows its inner edges.
- "Show all", "Hide all", "All solid" and "Show only this" buttons; count of
  hidden and transparent components.
- Visibility and opacity also apply to saved pictures, the A4 sheet and
  measurement snapping. `--hide` and `--opacity` options for testing.

### Fixed
- Long footprint and 3D model names no longer overflow the selected
  component's card.

## 0.2.0 — 2026-12-28

### Added
- Multilingual interface: English (main language), Italian, French, Spanish,
  Portuguese and German.
- The language follows the operating system or is chosen by hand in
  Appearance → Language; the choice is remembered. `--lang` option for
  testing.
- Texts in translation files outside the code (`locales/<language>/main.ftl`,
  Fluent format), built into the program; a `locales` folder next to the
  program replaces them without rebuilding.
- A4 sheet, suggested file names, open and save dialogs and messages
  translated into the chosen language; accented letters drawn on the sheet as
  well.

### Libraries
- `fluent-bundle` (Mozilla's Fluent translation system), `unic-langid`
  (language codes), `sys-locale` (operating system language).

## 0.1.0 — 2026-12-28

First version recorded in Git.

### Added
- Opening `.kicad_pcb` boards and `.kicad_pro` projects (opens the linked
  board), with a filtered open dialog and file drag and drop.
- Component 3D models from STEP and WRL files; simple blocks when a model is
  missing.
- 3D drawing done by the program on several processor cores, with
  supersampling when still, multi-level textures and sharper areas when the
  view gets closer.
- Silkscreen, solder mask (six colours) and copper; holes, vias and outline.
- Preset views (3D, top, bottom, front, back, left, right), perspective or
  parallel view, axes, component selection with an information card.
- Drawing styles: solid, solid with edges, hidden line and wireframe.
- Measurements overlaid on the 3D view: two clicks per measurement, snapping
  to pads, holes and board edges, list with ΔX, ΔY, ΔZ offsets.
- Saving the view as PNG or JPG (also at double resolution), with the
  measurements.
- A4 sheet with frame and title block (title, revision, file, date, company,
  style, scale), with the current view or four dimensioned views to scale;
  saved as PDF, PNG or JPG.
- GPUI-Kit interface: custom title bar with the window buttons,
  File / View / Appearance / Help menus, toolbar, sidebar with collapsible
  sections, component list filling the free space.
- Light, dark or system theme, and a separate 3D view background.
- Command-line options for testing: `--screenshot`, `--export`, `--sheet`,
  `--bench`, `--style`, `--measure`, `--view`, `--camera`, `--zoom`, `--theme`.
