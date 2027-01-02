# KiCad 3Dxplorer — English (main language)
# Every other language falls back to these texts when a message is missing.
# { $name } marks a value the program fills in.

## General

sample-board-name = Sample board
default-stem = board
file-view-name = { $stem }-3d-view.png
file-sheet-name = { $stem }-A4-sheet.pdf
error-open = Cannot open { $name }: { $error }
error-board = { $name }: { $error }
error-not-kicad = not a KiCad board file (found '{ $kind }')
error-bad-image = invalid image
error-pdf-use-sheet = for PDF, use the A4 sheet export
notice-image-saved = Picture saved: { $file } ({ $w }×{ $h })
notice-save-failed = Saving failed: { $error }
notice-sheet-preparing = Preparing the A4 sheet…
notice-sheet-saved = A4 sheet saved: { $file }

## Views

preset-iso = 3D
preset-top = Top
preset-bottom = Bottom
preset-front = Front
preset-back = Back
preset-left = Left
preset-right = Right

## Drawing styles

style-solid = Solid
style-solid-edges = Solid with edges
style-hidden-line = Hidden lines
style-wireframe = Wireframe

## Solder mask colours

mask-green = Green
mask-red = Red
mask-blue = Blue
mask-black = Black
mask-white = White
mask-purple = Purple

## Board sides

side-top = Top
side-bottom = Bottom

## Menus

menu-file = File
menu-view = View
menu-look = Appearance
menu-help = Help
file-open = Open board or project…
file-reload = Reload
file-sample = Open example board (Tiny Tapeout)
file-save-image = Save picture of the view…
file-save-image-2x = Save high-resolution picture (2×)…
file-sheet-header = A4 sheet with title block (PDF, PNG or JPG)
file-sheet-current = Export A4 sheet: current view…
file-sheet-four = Export A4 sheet: four views to scale…
file-quit = Exit
view-fit = Fit to window
view-perspective = Perspective
view-axes = Show axes
view-style-header = Drawing style
view-measures-header = Measurements
measure-mode = Measure mode
measure-snap-menu = Snap to pads and edges
measure-clear-all-menu = Clear all measurements
look-theme = Theme
theme-system = Same as system
theme-light = Light
theme-dark = Dark
look-bg = 3D view background
bg-auto = Follow the theme
look-language = Language
language-system = Same as system ({ $name })
help-mouse = Mouse controls
help-left = Left button: rotate the board
help-right = Right button or Shift: pan
help-wheel = Wheel: zoom in / out
help-double = Double click: centre on a component
help-measure-click = Click: first point, then second point
help-measure-cancel = Right button: cancel the started point
help-example-credit = Example board: Tiny Tapeout 4+ demo board by Pat Deegan
help-example-licence = Licence: Apache 2.0

## Toolbar

tb-open = Open…
tb-open-tip = Open a board (.kicad_pcb) or a project (.kicad_pro)
tb-reload-tip = Reload the board from its file
tb-save = Save picture
tb-save-tip = Save the current view as PNG or JPG
tb-fit = Fit
tb-fit-tip = Show the whole board
tb-style-tip = Drawing style: solid, with edges, hidden lines or wireframe
tb-measure = Measure
tb-measure-tip = Click two points of the board to measure their distance
tb-sheet = A4 sheet
tb-sheet-tip = Export an A4 sheet with title block (PDF, PNG or JPG)
tb-sheet-current = Current view…
tb-sheet-four = Four views to scale…

## Sidebar

sec-view = View
sec-mask = Mask colour
sec-board = Board
sec-measures = Measurements ({ $n })
sec-components = Components ({ $n })
sw-components = Components
sw-smd = SMD components
sw-tht = Through-hole components
sw-models = 3D models (STEP / WRL)
sw-solder = Solder joints
sw-solder-tip = Solder on the pads of fitted components
sw-dnp = Not-fitted parts (DNP)
sw-dnp-tip = Show parts marked "do not populate" as if they were fitted
sw-silk = Silkscreen
sw-mask = Solder mask
sw-copper = Copper
sw-axes = Axes
sw-gpu = Draw with the graphics card
sw-gpu-tip = Draw the 3D view on the graphics card (GPU) instead of the processor: much faster on large boards
sw-real = Realistic look
sw-real-tip = Lighting at every pixel, shiny metal and solder reflecting a studio, and shadows (graphics card only)
sw-pt = Path tracing (when still)
sw-pt-tip = When the view stops moving, refine it into a path-traced picture: light bouncing between parts, true reflections and soft shadows (graphics card)
notice-gpu-failed = Graphics card not available: the 3D view is drawn by the processor
info-title = Title
info-size = Size
info-thickness = Thickness
info-layers = Copper layers
info-components = Components
info-tracks = Tracks
info-vias = Vias / holes
info-models = 3D models found
info-models-value = { $loaded } of { $total }
info-outline-estimated = Outline not found: estimated shape
tag-bottom = bottom
tag-dnp = DNP
measure-delete-tip = Delete this measurement
measure-hint-off = Turn on measure mode, then click two points of the board.
measure-hint-second = Click the second point (right button to cancel).
measure-hint-first = Click the first point. You can still rotate by dragging.
measure-snap = Snap to pads, holes and edges
measure-clear-all = Clear all

## Selected component

sel-close = Close
sel-value = Value
sel-footprint = Footprint
sel-side = Side
sel-position = Position
sel-rotation = Rotation
sel-pads = Pads
sel-mounting = Mounting
mount-tht = through-hole
mount-smd = surface mount (SMD)
sel-model = 3D model
model-missing = file not found (simple block)
model-box = none (simple block)
model-none = none

## 3D view and status bar

hint-measure-second = Measure: click the second point  ·  Right: cancel  ·  Drag: rotate
hint-measure-first = Measure: click the first point  ·  Drag: rotate  ·  Wheel: zoom
hint-default = Left: rotate  ·  Right / Shift: pan  ·  Wheel: zoom  ·  Double click: centre
status-selected = Selected: { $reference } ({ $value })
status-idle = Click a component to see its details · drop a .kicad_pcb or .kicad_pro file here
status-view = View: yaw { $yaw }°, pitch { $pitch }°, distance { $dist } mm
status-stats = { $tris } triangles · { $ms } ms
status-pt = Path traced: { $n } samples

## File dialogs

dlg-open-title = Open KiCad board
dlg-filter-both = KiCad boards and projects (*.kicad_pcb, *.kicad_pro)
dlg-filter-pcb = KiCad boards (*.kicad_pcb)
dlg-filter-pro = KiCad projects (*.kicad_pro)
dlg-filter-png = PNG image (*.png)
dlg-filter-jpg = JPEG image (*.jpg)
dlg-filter-pdf = PDF document (*.pdf)
dlg-save-image-title = Save picture of the view
dlg-sheet-title = Export A4 sheet

## A4 drawing sheet (printed in capitals)

sheet-view-top = Top view
sheet-view-front = Front view
sheet-view-right = Right side view
sheet-view-3d = 3D view (not to scale)
sheet-scale-caption = { $view }  (scale { $scale })
sheet-current-caption = View: { $style }
sheet-not-available = N/A
sheet-drawn-with = Drawn with KiCad 3Dxplorer
cart-title = Title
cart-revision = Revision
cart-file = File
cart-date = Date
cart-company = Company / notes
cart-style = Style
cart-scale = Scale
cart-units = Units
cart-format = Format
cart-sheet = Sheet

## Components: visibility and opacity

comp-eye-tip = Show or hide this component
comp-show-all = Show all
comp-hide-all = Hide all
comp-all-solid = All solid
comp-status = { $hidden } hidden · { $faded } see-through
sel-visible = Visible
sel-opacity = Opacity
sel-isolate = Show only this

## Lighting panel over the 3D view
light-title = Light
light-tip = Change the light of the realistic look and path tracing
light-studio = Studio
light-sun = Sun
light-softbox = Softbox
light-overcast = Overcast
light-intensity = Strength
light-position = Position
light-angles = Direction { $az }°, height { $el }°
light-pad-hint = Drag the dot: centre = overhead, edge = low, bottom = your side
light-reset = Back to the usual light
light-close = Close

## MCP server for AI agents
view-mcp = Let AI agents control this window (MCP)
notice-mcp = Agent { $tool }
notice-mcp-on = AI agents can now control this window (MCP)
notice-mcp-off = AI agents can no longer control this window
notice-mcp-failed = Agent control could not start: { $error }
status-mcp-tip = AI agents connected through kicad-3dxplorer --mcp control this window

## Menus: submenus with the current choice
view-presets = Preset view: { $current }
view-style-sub = Drawing style: { $current }
look-theme-sub = Theme: { $current }
look-bg-sub = 3D view background: { $current }
look-language-sub = Language: { $current }

## Layer stack and nets
sec-layers = Layer stack
sec-nets-plain = Nets
sec-nets = Nets ({ $n })
sw-stack = Show the layer stack
sw-stack-tip = Draw the board as its layers, to scale: copper, insulating layers, solder mask, silkscreen
layers-explode = Explode
layer-solo = Only this
layer-prev = Layer above
layer-next = Layer below
layers-show-all = Show all layers
layer-opacity = Opacity
layer-color = Colour
layer-visible-tip = Show or hide this layer
layers-hint = Pick a layer to change its colour and opacity, or to see it alone; the arrows step from one layer to the next.
layers-off-hint = Turn on the layer stack to see each layer of the board, pull them apart and change how each one looks.
kind-copper = copper
kind-dielectric = insulating layer
kind-mask = solder mask
kind-silk = silkscreen
kind-paste = solder paste
nets-hint = Click a net, or click copper in the view, to highlight it on every layer.
nets-none = This board has no nets.
net-pads = { $n } pads
net-info = { $pads } pads · { $vias } vias · { $len } mm of track
net-layers = Layers: { $layers }
net-clear = Stop highlighting
