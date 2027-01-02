<p align="center">
  <img src="assets/icon/app.png" width="128" alt="KiCad 3Dxplorer icon">
</p>

<h1 align="center">KiCad 3Dxplorer</h1>

<p align="center">
  <a href="https://github.com/zzambia/kicad-3dxplorer/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/zzambia/kicad-3dxplorer?logo=github&amp;color=2f7d46"></a>
  <a href="https://github.com/zzambia/kicad-3dxplorer/actions/workflows/release.yml"><img alt="Release build status" src="https://github.com/zzambia/kicad-3dxplorer/actions/workflows/release.yml/badge.svg"></a>
  <a href="https://github.com/zzambia/kicad-3dxplorer/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/zzambia/kicad-3dxplorer/total?color=2f7d46"></a>
  <a href="#download"><img alt="Platforms: Windows x64, Windows ARM64, macOS Apple Silicon" src="https://img.shields.io/badge/platforms-Windows%20x64%20%7C%20Windows%20ARM64%20%7C%20macOS-0078D4"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue"></a>
  <a href="CHANGELOG.md"><img alt="Changelog" src="https://img.shields.io/badge/changelog-semver-orange"></a>
  <br>
  <img alt="Written in Rust with GPUI-Kit" src="https://img.shields.io/badge/Rust-GPUI--Kit-B7410E?logo=rust&amp;logoColor=white">
  <img alt="Ray tracing on Vulkan, DirectX 12 and Metal" src="https://img.shields.io/badge/ray%20tracing-Vulkan%20%7C%20DirectX%2012%20%7C%20Metal-6f42c1">
  <img alt="Six languages" src="https://img.shields.io/badge/languages-EN%20IT%20FR%20ES%20PT%20DE-informational">
</p>

<p align="center">
  A fast desktop 3D viewer for <a href="https://www.kicad.org/">KiCad</a> printed circuit boards,<br>
  written in Rust with a <a href="https://crates.io/crates/gpui-kit">GPUI-Kit</a> interface.
</p>

![KiCad 3Dxplorer: the example board path-traced, with the lighting panel open](docs/screenshots/main-window.jpg)

Open a `.kicad_pcb` board (or a `.kicad_pro` project) and turn it around in
3D with its components, solder joints, silkscreen, solder mask and copper.
Switch on the realistic look and, when the view is still, it refines into a
path-traced picture, on the graphics card's ray-tracing hardware where there
is one; a panel over the view sets the light. You can take measurements on
the board, hide components or make them see-through, and export pictures or
an A4 drawing sheet with a title block.

> KiCad 3Dxplorer is an independent project. It is not made by or affiliated
> with the KiCad project.

## Screenshots

| | |
|---|---|
| ![A DIP switch and its resistors, path-traced in sunlight](docs/screenshots/pathtraced-dip-switch.jpg) | ![A TSSOP chip with its solder joints, path-traced in the studio light](docs/screenshots/pathtraced-tssop.jpg) |
| Path tracing in sunlight: shadows, reflections and light bounced between the parts. | Close-up of the solder joints and gull-wing leads, studio light. |
| ![Dark theme, solid with edges, a selected switch and a measurement of the board width](docs/screenshots/dark-theme-measure.jpg) | ![A4 drawing sheet with four dimensioned views and a title block](docs/screenshots/a4-sheet.jpg) |
| Dark theme, solid with edges: a selected component and a measurement. | A4 drawing sheet: four dimensioned views to scale and a title block. |
| ![The board drawn as its layer stack, pulled apart, with the +5V net highlighted](docs/screenshots/layer-stack.jpg) | ![The +5V net highlighted on the board, with the list of nets](docs/screenshots/net-highlight.jpg) |
| Layer stack, exploded: copper, insulating layers, solder mask and silkscreen to scale, each with its own colour and opacity. | Net highlighting: pick a net in the list or click copper; it lights up on every layer. |

All screenshots show the built-in example board, the
[Tiny Tapeout 4+ demo board](#example-board).

## Download

Ready-made programs are on the [Releases](https://github.com/zzambia/kicad-3dxplorer/releases/latest) page, one zip
per platform:

| File | For |
|---|---|
| `kicad-3dxplorer-vX.Y.Z-windows-x64.zip` | Windows 10/11 on Intel or AMD processors |
| `kicad-3dxplorer-vX.Y.Z-windows-arm64.zip` | Windows 11 on ARM (Snapdragon X) |
| `kicad-3dxplorer-vX.Y.Z-macos-arm64.zip` | Macs with Apple Silicon. The program is not signed: the first time, right-click it and choose **Open** |

Unzip it and start `kicad-3dxplorer`, keeping the files of the zip together.
`SHA256SUMS.txt` on the same page lists the checksums of the zips.

## Features

- **Boards and projects**: opens `.kicad_pcb` files, and `.kicad_pro` projects
  (it finds the linked board). Use the open dialog or drop a file on the window.
- **Example board**: starts with a real board,
  the [Tiny Tapeout 4+ demo board](https://github.com/TinyTapeout/tt-demo-pcb),
  with every 3D model it shows, even without KiCad installed (see
  [Example board](#example-board)).
- **3D models**: reads component models from STEP and VRML (`.wrl`) files,
  resolving KiCad path variables such as `${KICAD8_3DMODEL_DIR}` and
  `${KIPRJMOD}`, and the standard KiCad install folders. A simple block
  stands in when a model is missing.
- **Fast rendering**: the 3D view is drawn on the graphics card (Direct3D 11)
  by default, or by the program's own renderer on all processor cores
  (**View → Draw with the graphics card**). If the graphics card cannot be
  used, the program switches to the processor by itself. Pictures are drawn
  in the background, so the interface never waits for them. The view is
  supersampled when still, uses multi-level textures, and gets sharper
  patches when you zoom in, so silkscreen text stays readable. Round parts
  are shaded smoothly.
- **Realistic look** (optional, graphics card): lighting at every pixel,
  shiny metal and solder reflecting a studio, glossy solder mask, and soft
  shadows.
- **Path tracing** (optional, with the realistic look): when the view is
  still it refines into a path-traced picture (bounced light, true
  reflections, soft shadows), on the graphics card. When the graphics card
  has ray-tracing hardware it is used through [wgpu](https://wgpu.rs/)
  ray queries, on the graphics interface of the running platform: Vulkan
  (Snapdragon/Adreno, NVIDIA, AMD, Intel), Direct3D 12 (NVIDIA, AMD, Intel)
  or Metal (Apple Silicon). That is 10–20 times faster than the fallback, a
  compute-shader path tracer on Direct3D 11 with a compressed wide BVH built
  by [obvhs](https://crates.io/crates/obvhs) (Windows). The status bar shows
  which one is drawing, e.g. `GPU · RT · Vulkan · Adreno X2-90 GPU`.
- **Lighting**: a **Light** button over the 3D view opens a small panel to
  choose the kind of light (studio, sun, soft box, overcast sky), its
  strength, and its position, by dragging a dot on a round pad: the centre is
  straight above the board, the rim is low over the horizon, and the bottom of
  the pad is the viewer's side. It lights the realistic look and path tracing.
- **Layer stack**: the board drawn as its layers, to scale from the
  board's stackup (copper layers with their tracks, pads, vias and zone
  fills; insulating layers; solder mask; silkscreen; paste). An **Explode**
  slider pulls them apart. Each layer can be hidden, made see-through or
  recoloured, or shown alone, stepping from one layer to the next; the
  components ride on the outer layers.
- **Net highlighting**: every net of the board in a list (with pad count,
  vias, track length and copper layers); pick one, or click copper in the
  view, and its tracks, pads, vias and zones light up on every layer, in the
  ordinary view and in the layer stack.
- **Board look**: silkscreen, solder mask in six colours, copper, holes,
  vias and the board outline, and solder joints on the pads of fitted parts
  (concave fillets up each part's leads and end caps, fillets round
  through-hole pins; can be turned off).
- **Views**: 3D, top, bottom, front, back, left and right presets; perspective
  or parallel projection; axes.
- **Drawing styles**: solid, solid with edges, hidden line, and wireframe.
- **Not-fitted parts**: parts marked "do not populate" are left off the
  board, as built; a switch shows them fitted and soldered anyway.
- **Components**: a list of all components (only the visible rows are built,
  so long lists stay fast). Click one to see its reference,
  value, footprint and 3D model. Each component can be shown or hidden, or
  made partly transparent with an opacity slider. You can also show only that
  component.
- **Measurements**: click two points to measure a distance, overlaid on the
  3D view. Points snap to pads, holes and board edges, and each measurement
  lists its ΔX, ΔY and ΔZ.
- **Export**:
  - a picture of the view as PNG or JPG, also at double resolution;
  - an A4 sheet with frame and title block, as PDF, PNG or JPG, with the
    current view or four dimensioned views to scale.
- **Interface**: a custom title bar with the menus and window buttons, a
  toolbar, and a sidebar with collapsible sections. The themes are light, dark
  or same as system, and the 3D view background can be set separately.
- **MCP server for AI agents**: `kicad-3dxplorer --mcp` lets assistants
  such as Claude open boards, look up components, set the view, look and
  light, measure, and render pictures or drawing sheets; it can also drive
  the open window (see [MCP server](#mcp-server-for-ai-agents)).
- **Languages**: English, Italian, French, Spanish, Portuguese and German.
  The language follows the operating system or is chosen in
  **Appearance → Language**. See [`locales/README.md`](locales/README.md).

## Mouse controls

| Action | Mouse |
|---|---|
| Rotate | Left button drag |
| Pan | Right button drag, or Shift + drag |
| Zoom | Wheel |
| Centre on a point | Double click |
| Select a component | Click |
| Measure | **Measure** in the toolbar, then click two points (right click cancels) |

## Building

You need a recent stable [Rust](https://rustup.rs/) toolchain. On Windows you
also need the Windows SDK, which comes with the Visual Studio Build Tools; it
puts the icon and version information into the `.exe`.

```sh
cargo build --release
```

The program is written to `target/release/kicad-3dxplorer(.exe)`.

The development profile is also optimised (`opt-level = 2`), because the 3D
view is drawn on the processor and would be too slow without optimisation.

The program has been developed and tested on Windows. GPUI also supports
macOS and Linux, but the native open and save dialogs are written for Windows
only. On macOS and Linux the view is drawn by the processor renderer; path
tracing is offered there when the graphics card has ray-tracing hardware
(Metal on Apple Silicon, Vulkan on Linux), without the realistic look while
the view moves and without edge lines on the path-traced picture. The release
workflow builds a macOS (Apple Silicon) version as well; it is not signed, so
macOS asks for confirmation the first time it is opened.

## Running

```sh
kicad-3dxplorer                      # opens with the example board (Tiny Tapeout)
kicad-3dxplorer path/to/board.kicad_pcb
kicad-3dxplorer path/to/project.kicad_pro
```

### Command-line options

These options exist mostly for testing and for scripted exports. Where an
option takes a board, `-` means the example board.

| Option | Meaning |
|---|---|
| `--export <board> <picture.png\|jpg>` | Save a picture of the 3D view and exit, without a window (default `view.png`); add `--gpu` to draw it on the graphics card, `--moving` for the quick picture shown while turning |
| `--sheet <board> <out.pdf\|png\|jpg> [current\|four]` | Make an A4 sheet and exit, without a window (default `sheet.pdf`, four views) |
| `--bench <board> <report.txt>` | Time the 3D renderer without a window, stage by stage, and write a report |
| `--model-info <file.step\|wrl>` | Load one 3D model and print its size and where it sits, in millimetres |
| `--part-boxes <board\|-> <out.json>` | Write the box each component's 3D model fills on the board (KiCad coordinates), for checking model placement against KiCad's own export; add `--no-solder` to leave the solder joints out |
| `--dump-triangles <board\|-> <file>` | Write the camera and all triangles of the scene to a binary file, for comparing path tracers; see [`docs/PATHTRACERS.md`](docs/PATHTRACERS.md) |
| `--profile <report.txt> [frames]` | Turn the board by itself as if dragged and report where each frame's time goes (interface, 3D stages, GPU upload); see [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md) |
| `--cpu` | Start with the processor renderer instead of the graphics card |
| `--no-solder` | Start without solder joints on the pads |
| `--dnp` | Also show parts marked "do not populate", fitted and soldered |
| `--realistic` | Start with the realistic look (graphics card; with `--export --gpu` too) |
| `--rt auto\|vulkan\|dx12\|metal\|off` | Graphics interface for hardware ray tracing (default `auto`: a separate graphics card first, then Vulkan or Metal before Direct3D 12); `off` uses the Direct3D 11 path tracer |
| `--pathtrace [samples]` | Start with path tracing; with `--export`, save a path-traced picture of that many samples (default 128) |
| `--light <kind>,<strength>,<azimuth>,<elevation>` | Light of the realistic look and path tracing: `studio`, `sun`, `softbox` or `overcast`, strength (1 = normal, up to 2), direction and height in degrees, e.g. `sun,1.2,200,30` (also with `--export`) |
| `--light-panel` | Open the lighting panel at start |
| `--stack` | Start with the layer stack shown |
| `--explode <0..1>` | How far apart the layers of the stack are drawn |
| `--net <name>` | Highlight that net from the start (also with `--export`) |
| `--mcp [board]` | Run the MCP server for AI agents on standard input and output, without a window (see [MCP server](#mcp-server-for-ai-agents)) |
| `--mcp-window` | Let AI agents control this window from the start |
| `--size <width>x<height>` | Window size in logical pixels, e.g. `1920x1080` |
| `--screenshot <file.png>` | Open the window, draw about 120 frames, save a picture of the window and exit |
| `--click x,y`, `--hover x,y` | With `--screenshot`: click or point at a place in the window first (logical pixels; can be repeated, in order), e.g. `--click 227,17` opens the View menu |
| `--style solid\|edges\|hidden\|wire` | Drawing style |
| `--view iso\|top\|bottom\|front\|back\|left\|right` | Preset view |
| `--camera yaw,pitch,distance,x,y` | Exact camera (degrees and board millimetres) |
| `--zoom <factor>` | Zoom in (`2` = twice as close) |
| `--ortho` | Parallel projection instead of perspective |
| `--measure x1,y1,z1,x2,y2,z2` | Add a measurement (board millimetres; can be repeated) |
| `--measure-mode` | Start with the measure tool active |
| `--select <reference>` | Select a component, e.g. `U1` |
| `--hide R1,C3` | Hide components |
| `--opacity U1=0.3,J2=0.5` | Make components see-through (0 = invisible, 1 = solid) |
| `--theme light\|dark\|system` | Interface theme |
| `--lang en\|it\|fr\|es\|pt\|de` | Interface language for this run |
| `--open 0,1,4` | Sidebar sections to open (0 view, 1 mask colour, 2 board, 3 measurements, 4 components) |

Example:

```sh
kicad-3dxplorer --sheet my_board.kicad_pcb my_board.pdf four --style hidden
```

## MCP server for AI agents

KiCad 3Dxplorer has a built-in [Model Context Protocol](https://modelcontextprotocol.io)
server, so AI assistants (Claude Desktop, Claude Code and other MCP clients)
can work with boards. Started as `kicad-3dxplorer --mcp [board]`, it talks
MCP on standard input and output and needs no window.

**Claude Code:**

```sh
claude mcp add kicad-3dxplorer -- "C:\path\to\kicad-3dxplorer.exe" --mcp
```

**Claude Desktop** (`claude_desktop_config.json`) or other clients:

```json
{
  "mcpServers": {
    "kicad-3dxplorer": {
      "command": "C:\\path\\to\\kicad-3dxplorer.exe",
      "args": ["--mcp"]
    }
  }
}
```

| Tool | What it does |
|---|---|
| `open_board` | Open a `.kicad_pcb` or `.kicad_pro` (without a path: the example board) |
| `board_info` | Title, size, thickness, layers, component counts, 3D models found or missing, current view, look and light |
| `list_components` | Components with value, footprint, side, position, rotation, mounting, DNP and 3D model; filter by text, side or missing model |
| `component_info` | Everything about one component, including its 3D model file |
| `set_view` | Preset, angles, distance, target, zoom, focus on a component, perspective, drawing style |
| `set_look` | Realistic look, path tracing, components, 3D models, solder joints, DNP parts, silkscreen, mask colour, copper, axes, background |
| `set_light` | Kind of light, strength and position |
| `set_components` | Show, hide, fade, isolate and select components |
| `list_nets` | Nets with pad counts, vias, track length and copper layers |
| `highlight_net` | Highlight a net by name on every layer |
| `set_layer_stack` | Show the layer stack, pull it apart, hide, fade, recolour or isolate layers |
| `measure`, `clear_measurements` | Distance between components or points, with ΔX, ΔY, ΔZ, drawn on the view |
| `render_view` | A picture of the view (JPEG or PNG, path-traced when on), returned to the agent and optionally saved |
| `export_sheet` | A4 drawing sheet as PDF, PNG or JPG |

Coordinates are KiCad board millimetres (y down).

**Controlling the open window.** With **View → Let AI agents control this
window (MCP)** on (or the window started with `--mcp-window`), the same tools
act on that window, so you see what the agent does; the status bar shows
**MCP**. The window then listens on 127.0.0.1 only, on a port it writes,
with a random key, to `mcp-window.json` in the settings folder; calls without
the key are refused. Turning the switch off, or closing the window, ends it.

## Settings

The chosen language is stored in `%APPDATA%\KiCad 3Dxplorer\settings.ini`
on Windows.

## Project layout

| Path | Contents |
|---|---|
| `src/main.rs` | Window, interface, menus, sidebar and command-line options |
| `src/pcb.rs`, `src/sexpr.rs` | Reading KiCad board files (S-expressions) |
| `src/scene.rs` | Building the 3D scene from the board and its models |
| `src/step.rs`, `src/vrml.rs` | STEP and VRML 3D model readers, model path resolution |
| `src/render.rs` | Multi-threaded software renderer (z-buffer, supersampling, transparency) |
| `src/smooth.rs` | Corner normals for smooth shading of curved surfaces |
| `src/cluster.rs` | Groups of triangles with bounding boxes for culling, and simplified copies |
| `src/gpu.rs`, `src/gpu.hlsl` | Direct3D 11 renderer and its shaders (Windows) |
| `src/gpu_pt.hlsl` | Fallback path tracer (Direct3D 11 compute shader, CWBVH traversal adapted from Tray Racing) |
| `src/hwrt.rs`, `src/hwrt.wgsl` | Path tracer on ray-tracing hardware (wgpu ray queries: Vulkan, Direct3D 12, Metal) |
| `licenses/` | Licences of code adapted from other projects |
| `src/edges.rs` | Edges for the line drawing styles |
| `src/texture.rs` | Silkscreen, mask and copper textures with levels of detail |
| `src/overlay.rs` | Measurements drawn over the 3D view |
| `src/sheet.rs`, `src/font.rs` | A4 sheet with title block, and its line font |
| `src/dialogs.rs` | Native open and save dialogs |
| `src/stack.rs` | Layer stack and nets: each layer's shapes, their 3D layout (exploded or not), net highlight and picking |
| `src/mcp.rs` | MCP server for AI agents: tools, JSON-RPC on standard input and output, link to the open window |
| `src/i18n.rs` | Language choice and Fluent translations |
| `src/example.rs` | The example board: unpacks it from the program on first use |
| `src/sample.rs` | A small drawn board, used if the example cannot be unpacked |
| `assets/sample/tinytapeout-demo/` | The example board and the 3D models it uses, with its licence and `NOTICE.md` |
| `locales/` | Translation files, one folder per language |
| `docs/PERFORMANCE.md` | Frame-time profile, optimisations and their results |
| `docs/screenshots/` | The pictures in this README |
| `docs/PATHTRACERS.md` | Comparison of the built-in path tracer with other path tracers and hardware ray tracing |
| `assets/icon/` | Program icon (`.ico` and `.png`) |
| `tools/make_icon.py` | Script that draws the icon (needs Python with Pillow) |
| `tools/third_party_licenses.py` | Writes the README's list of third-party Rust libraries by licence (`--check` tells whether it is current) |
| `LICENSE` | The MIT License of the source code |
| `tools/release_notes.py` | Checks a tag against `Cargo.toml` and prints its changelog section (used by the release workflow) |
| `.github/workflows/release.yml` | Builds and publishes a release for every version tag |
| `build.rs` | Puts the icon and version information into the Windows `.exe` |

## Versioning and releases

The badges at the top of this README (latest release, build status,
downloads) are read live from GitHub.

The project follows [Semantic Versioning](https://semver.org/). Each release
is tagged in Git as `vMAJOR.MINOR.PATCH`, and the changes are listed in
[`CHANGELOG.md`](CHANGELOG.md).

Pushing a tag starts the **Release** workflow
([`.github/workflows/release.yml`](.github/workflows/release.yml)) on GitHub:

1. it checks that the tag matches `version` in `Cargo.toml` (and stops if not);
2. it builds the program for Windows x64, Windows ARM64 and macOS (Apple
   Silicon; if that build fails, the Windows release still goes out);
3. it draws the example board with the x64 and macOS builds as a quick test;
4. it publishes a GitHub release named after the version, with one zip per
   platform (the program, this README, the changelog and the translation
   files), a `SHA256SUMS.txt` file, and that version's changelog section as
   the release notes.

To make a release:

```sh
# after setting the version in Cargo.toml and adding its CHANGELOG section
git commit -am "Version 0.5.2"
git tag -a v0.5.2 -m "KiCad 3Dxplorer 0.5.2"
git push --follow-tags
```

A release can be rebuilt from **Actions → Release → Run workflow** with an
existing tag. Tags with a suffix (for example `v0.6.0-beta.1`) are published
as pre-releases.

## Example board

The example is the **TinyTapeout 4+ Demoboard** (rev 0.9.4), © 2023 Pat
Deegan, Psychogenic Technologies, for the [Tiny Tapeout](https://tinytapeout.com)
project ([TinyTapeout/tt-demo-pcb](https://github.com/TinyTapeout/tt-demo-pcb)),
under the Apache License 2.0, as shipped among KiCad 10's demo projects. It
is a dense four-layer board with an RP2040, headers, PMOD sockets, DIP
switches and a 7-segment display.

The board file, its project file and licence, and every 3D model it shows
(the three from its own library, plus the standard KiCad library models it
uses) are in
[`assets/sample/tinytapeout-demo`](assets/sample/tinytapeout-demo); its
[`NOTICE.md`](assets/sample/tinytapeout-demo/NOTICE.md) gives the details.
The program unpacks these files into
`%LOCALAPPDATA%\KiCad 3Dxplorer\examples` the first time the example is
opened, so the example looks complete even where KiCad is not installed.
KiCad 3Dxplorer is not made by or affiliated with Tiny Tapeout, Psychogenic
Technologies or KiCad.

## Libraries

KiCad 3Dxplorer is built on these Rust crates (versions as in `Cargo.toml`;
`Cargo.lock` pins the exact ones, about 890 packages in all with their own
dependencies):

| Crate | Version | Platforms | Licence | Used for |
|---|---|---|---|---|
| [gpui-kit](https://crates.io/crates/gpui-kit) | 1.2 | all | Apache-2.0 | The window and interface: GPUI, GPUI Component widgets, Lucide icons; `test-support` for `--screenshot` |
| [image](https://crates.io/crates/image) | 0.25 | all | MIT or Apache-2.0 | Saving pictures as PNG and JPG |
| [flate2](https://crates.io/crates/flate2) | 1.2 | all | MIT or Apache-2.0 | Packing the example board into the program (at build time) and unpacking it |
| [fluent-bundle](https://crates.io/crates/fluent-bundle) | 0.16 | all | MIT or Apache-2.0 | Translations (Fluent files in `locales/`) |
| [unic-langid](https://crates.io/crates/unic-langid) | 0.9 | all | MIT or Apache-2.0 | Language identifiers for the translations |
| [sys-locale](https://crates.io/crates/sys-locale) | 0.3 | all | MIT or Apache-2.0 | The system language, for the default interface language |
| [rayon](https://crates.io/crates/rayon) | 1.12 | all | MIT or Apache-2.0 | Worker threads of the processor renderer and the scene builder |
| [wgpu](https://crates.io/crates/wgpu) | 30 | all | MIT or Apache-2.0 | Path tracing on ray-tracing hardware: ray queries on Vulkan, Direct3D 12 or Metal |
| [pollster](https://crates.io/crates/pollster) | 0.4 | all | MIT or Apache-2.0 | Waiting for wgpu's start-up and results |
| [bytemuck](https://crates.io/crates/bytemuck) | 1 | all | MIT, Apache-2.0 or Zlib | Data sent to the graphics card by wgpu |
| [earcut](https://crates.io/crates/earcut) | 0.4 | all | MIT or Apache-2.0 | Filling copper pours (tens of thousands of corners) and the board outline with triangles for the layer stack |
| [serde_json](https://crates.io/crates/serde_json) | 1 | all | MIT or Apache-2.0 | MCP messages (JSON-RPC) of the server for AI agents |
| [raw-window-handle](https://crates.io/crates/raw-window-handle) | 0.6 | all | MIT, Apache-2.0 or Zlib | The native window, for dialogs and window placement |
| [obvhs](https://crates.io/crates/obvhs) | 0.4 | Windows | MIT or Apache-2.0 | Compressed wide BVH (CWBVH) for the Direct3D 11 path tracer |
| [glam](https://crates.io/crates/glam) | 0.34 | Windows | MIT or Apache-2.0 | Vectors for building the BVH with obvhs |
| [windows](https://crates.io/crates/windows) | 0.62 | Windows | MIT or Apache-2.0 | Direct3D 11 renderer and shader compiler |
| [windows-sys](https://crates.io/crates/windows-sys) | 0.61 | Windows | MIT or Apache-2.0 | Native open and save dialogs, COM, keeping screenshot windows in the background |
| [winresource](https://crates.io/crates/winresource) | 0.1 | Windows, build only | MIT | Icon and version information in the `.exe` |

### Code, data and artwork from other projects

| What | From | Licence |
|---|---|---|
| CWBVH traversal in `src/gpu_pt.hlsl` | [Tray Racing](https://github.com/DGriffin91/tray_racing) by DGriffin91, HLSL by Tomasz Stachowiak; based on Ylitie et al., *Efficient Incoherent Ray Traversal on GPUs Through Compressed Wide BVHs* (2017) | MIT or Apache-2.0, see `licenses/tray_racing-LICENSE-MIT.txt` |
| Interface icons | [Lucide](https://lucide.dev), through gpui-kit | ISC |
| Example board | [Tiny Tapeout 4+ demo board](https://github.com/TinyTapeout/tt-demo-pcb), © 2023 Pat Deegan, Psychogenic Technologies | Apache-2.0, see [`NOTICE.md`](assets/sample/tinytapeout-demo/NOTICE.md) |
| 3D models from the example board's own library (three) | The same Tiny Tapeout board repository | Apache-2.0 |
| Standard 3D models used by the example board | [KiCad libraries](https://www.kicad.org/libraries/license/) (STEP models from KiCad 10) | CC-BY-SA 4.0 with an exception for designs that use them |

## Licence

The source code of KiCad 3Dxplorer is released under the
[MIT License](LICENSE), © 2026 Mario Vigliar.

Everything it is built with or ships keeps its own licence: the libraries
and the code, icons, example board and 3D models from other projects in
[Libraries](#libraries), and every Rust library below. The release zips
include `LICENSE` and the `licenses` folder.

### Third-party Rust libraries

<!-- third-party-licenses:start -->
The program is built with 561 Rust libraries (crates, counting indirect
ones; `Cargo.lock` gives their exact versions). Each keeps its own licence;
where a library offers a choice ("A OR B"), either applies. Written by
`tools/third_party_licenses.py`.

| Licence | Libraries |
|---|---|
| MIT OR Apache-2.0 | accesskit, accesskit_consumer, accesskit_macos, accesskit_windows, addr2line, adler32furious, aligned, allocator-api2, anes, annotate-snippets, anstream, anstyle, anstyle-parse, anstyle-query, anstyle-wincon, anyhow, arbitrary-chunks, arc-swap, arraydeque, arrayvec, as-slice, ash, async-channel, async-executor, async-fs, async-io, async-lock, async-net, async-process, async-signal, async-task, atomic, atomic-waker, autocfg, backtrace, base64, bit-set, bit-vec, bit_field, bitflags, bitstream-io, block-buffer, blocking, borsh, bstr, bumpalo, cast, cc, cfg-if, chacha20, clap, clap_builder, clap_lex, cmov, colorchoice, concurrent-queue, const-oid, core-foundation, core-foundation-sys, core-graphics, core-graphics-types, core-text, core_detect, cpufeatures, crc32fast, criterion, criterion-plot, crossbeam-deque, crossbeam-epoch, crossbeam-queue, crossbeam-utils, crypto-common, ctor, ctutils, data-url, digest, dirs, dirs-sys, displaydoc, document-features, dyn-clone, earcut, either, encoding_rs_io, enumn, env_filter, env_logger, equivalent, errno, etagere, euclid, event-listener, event-listener-strategy, fastrand, fdeflate, find-msvc-tools, fixedbitset, flate2, float-ord, fluent-bundle, fluent-langneg, fluent-syntax, flume, fnv, font-types, foreign-types, foreign-types-macros, foreign-types-shared, form_urlencoded, futf, futures, futures-channel, futures-concurrency, futures-core, futures-executor, futures-io, futures-lite, futures-macro, futures-sink, futures-task, futures-util, getrandom, gif, gimli, glam, glob, gpu-allocator, granit-parser, half, hash32, hashbrown, heapless, heck, html5ever, http, hybrid-array, idna, idna_adapter, image, image-webp, indexmap, intl-memoizer, intl_pluralrules, inventory, is_terminal_polyfill, itertools, itoa, jobserver, kurbo, lazy_static, libc, link-section, linktime-proc-macro, litrs, lock_api, log, lyon_geom, lyon_path, mac, markup5ever, markup5ever_rcdom, memmap2, mime, multiversion, multiversion-macros, multiversion_no_op, naga, naga-types, no_std_io2, nohash-hasher, normpath, notify-types, ntapi, num-bigint, num-derive, num-integer, num-rational, num-traits, num_cpus, object, obvhs, once_cell, once_cell_polyfill, page_size, parking, parking_lot, parking_lot_core, partition, paste, pastey, pathfinder_geometry, pathfinder_simd, percent-encoding, pin-project, pin-project-internal, pin-project-lite, piper, png, polling, pollster, polycool, ppv-lite86, presser, proc-macro-crate, proc-macro2, profiling, profiling-procmacros, proptest, proptest-macro, qoi, quick-error, quote, rand, rand_chacha, rand_core, rand_xorshift, range-alloc, raw-window-metal, rayon, rayon-core, rdst, read-fonts, ref-cast, ref-cast-impl, regex, regex-automata, regex-syntax, renderdoc-sys, resvg, ropey, roxmltree, rustc-demangle, rustc-hash, rustc_version, rustversion, rusty-fork, scopeguard, semver, serde, serde-saphyr, serde_core, serde_derive, serde_derive_internals, serde_json, serde_repr, serde_spanned, serde_urlencoded, sha2, shellexpand, shlex, signal-hook-registry, simdutf8, simplecss, siphasher, sirocco, skrifa, smallvec, smol, smol_str, stable_deref_trait, static_assertions, str_indices, string_cache, string_cache_codegen, svg_fmt, svgtypes, syn, sys-locale, target-features, tempfile, tendril, thiserror, thiserror-impl, thread_local, tinytemplate, toml, toml_datetime, toml_edit, toml_parser, toml_write, toml_writer, triomphe, ttf-parser, type-map, typenum, unarray, unic-langid, unic-langid-impl, unicase, unicode-bidi, unicode-id, unicode-script, unicode-segmentation, unicode-vo, unicode-width, url, usvg, utf-8, utf8_iter, utf8parse, utf_types, uuid, version_check, wait-timeout, waker-fn, wasm-bindgen, wasm-bindgen-macro, wasm-bindgen-macro-support, wasm-bindgen-shared, web-time, weezl, wgpu, wgpu-core, wgpu-core-deps-apple, wgpu-core-deps-windows-linux-android, wgpu-hal, wgpu-naga-bridge, wgpu-types, winapi, windows, windows-collections, windows-core, windows-future, windows-implement, windows-interface, windows-link, windows-numerics, windows-registry, windows-result, windows-strings, windows-sys, windows-targets, windows-threading, windows_aarch64_msvc, windows_x86_64_msvc, xml5ever, zed-font-kit, zeroize, zeroize_derive |
| MIT | aligned-vec, alloca, arg_enum_proc_macro, av-scenechange, base62, block2, built, bytes, cfg_aliases, color_quant, convert_case, core_maths, derive_more, derive_more-impl, embed-resource, equator, equator-macro, fax, float-cmp, fluent-uri, fontdb, globwalk, harfrust, http-body, imagesize, libm, loop9, lsp-types, markdown, maybe-rayon, mime_guess, new_debug_unreachable, nom, noop_proc_macro, objc-sys, objc2, objc2-app-kit, objc2-core-data, objc2-core-image, objc2-encode, objc2-foundation, objc2-metal, objc2-quartz-core, oorandom, ordered-float, phf, phf_codegen, phf_generator, phf_shared, pico-args, plotters, plotters-backend, plotters-svg, postage, precomputed-hash, rgb, rust-embed, rust-embed-impl, rust-embed-utils, rust-i18n, rust-i18n-macro, rust-i18n-support, schemars, schemars_derive, seahash, simd-adler32, simd_helpers, slab, spin, strict-num, strum, strum_macros, synstructure, sysinfo, taffy, tiff, tracing, tracing-attributes, tracing-core, vswhom, vswhom-sys, which, windows-capture, winnow, winreg, winresource, xmlwriter, y4m, zed-scap, zmij |
| Apache-2.0 | borsh-derive, ciborium, ciborium-io, ciborium-ll, codespan-reporting, gpui, gpui-base, gpui-component, gpui-component-macros, gpui-fast, gpui-fast-apple, gpui-fast-d3d11, gpui-fast-macos, gpui-fast-macros, gpui-fast-platform, gpui-fast-scheduler, gpui-fast-windows, gpui-kit, gpui-kit-assets, gpui-macros, gpui-pre-macros, gpui_bench_metrics, gpui_derive_refineable, gpui_http_client, gpui_platform, gpui_platform_apple, gpui_platform_macos, gpui_platform_windows, gpui_refineable, gpui_renderer_d3d11, gpui_scheduler, gpui_shared_string, gpui_sum_tree, gpui_util, similar, spirv, unicode-linebreak |
| MIT OR Apache-2.0 OR Zlib | bytemuck, bytemuck_derive, dispatch2, miniz_oxide, objc2-app-kit, objc2-cloud-kit, objc2-core-data, objc2-core-foundation, objc2-core-graphics, objc2-core-image, objc2-core-services, objc2-core-text, objc2-core-video, objc2-io-surface, objc2-metal, objc2-quartz-core, objc2-security, objc2-uniform-type-identifiers, objc2-user-notifications, raw-window-handle, tinyvec, zune-core, zune-inflate, zune-jpeg |
| Unicode-3.0 | icu_collections, icu_locale_core, icu_locale_fallback, icu_locale_fallback_data, icu_normalizer, icu_normalizer_data, icu_properties, icu_properties_data, icu_provider, icu_segmenter, icu_segmenter_data, litemap, potential_utf, tinystr, writeable, yoke, yoke-derive, zerofrom, zerofrom-derive, zerotrie, zerovec, zerovec-derive |
| MIT OR Unlicense | aho-corasick, byteorder, byteorder-lite, globset, ignore, jiff, jiff-core, jiff-static, jiff-tzdb, jiff-tzdb-platform, memchr, same-file, termcolor, walkdir, winapi-util |
| BSD-3-Clause | avif-serialize, exr, lebe, ravif, sha1_smol, tiny-skia, tiny-skia-path |
| BSD-2-Clause | arrayref, av1-grain, rav1e, v_frame |
| MIT OR Apache-2.0 OR BSD-2-Clause | mach2, zerocopy, zerocopy-derive |
| Zlib | foldhash, slotmap, zlib-rs |
| 0BSD | enum-iterator, enum-iterator-derive |
| Apache-2.0 OR BSD-3-Clause | moxcms, pxfm |
| MPL-2.0 | cbindgen, option-ext |
| (Apache-2.0 OR MIT) AND BSD-3-Clause | encoding_rs |
| (MIT OR Apache-2.0) AND Unicode-3.0 | unicode-ident |
| Apache-2.0 OR BSL-1.0 | ryu |
| Apache-2.0 OR CC0-1.0 | imgref |
| Apache-2.0 OR CC0-1.0 OR MIT-0 | dunce |
| Apache-2.0 OR GPL-2.0-only | self_cell |
| Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | rustix |
| BSL-1.0 | xxhash-rust |
| CC0-1.0 | notify |
| ISC | libloading |
| MIT OR Apache-2.0 OR 0BSD | adler2 |
<!-- third-party-licenses:end -->
